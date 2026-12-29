// Track each physical channel independently so changing leaders cannot fake
// sustained heat. Only a driver's critical trip point triggers critical urgency.
use std::{collections::HashMap, time::Instant};
#[derive(Clone, Debug)]
pub struct Probe {
    pub id: String,
    pub label: String,
    pub value: f64,
    pub warning: f64,
    pub critical: Option<f64>,
}
impl Probe {
    pub fn new(
        id: String,
        label: String,
        value: f64,
        default: f64,
        max: Option<f64>,
        crit: Option<f64>,
    ) -> Self {
        let plausible = |v: &f64| (30.0..=150.).contains(v);
        let critical = crit.filter(plausible);
        let warning = max
            .filter(plausible)
            .unwrap_or(default)
            .min(critical.unwrap_or(150.));
        Self {
            id,
            label,
            value,
            warning,
            critical,
        }
    }
    fn level(&self) -> u8 {
        if self.critical.is_some_and(|v| self.value >= v) {
            2
        } else if self.value >= self.warning {
            1
        } else {
            0
        }
    }
    fn message(&self) -> String {
        let limit = if self.level() == 2 {
            self.critical.unwrap()
        } else {
            self.warning
        };
        format!(
            "{} · {:.1} °C (limit {:.1} °C)",
            self.label, self.value, limit
        )
    }
}
#[derive(Default)]
struct Episode {
    since: Option<Instant>,
    sent: u8,
    last: Option<Instant>,
    last_level: u8,
}
#[derive(Default)]
pub struct Heat {
    states: HashMap<String, Episode>,
    pub current: Option<(u8, String)>,
}
impl Heat {
    pub fn sample(
        &mut self,
        probes: &[Probe],
        t: Instant,
        quiet: bool,
        muted: bool,
        cooldown: u64,
    ) -> Option<(u8, String)> {
        self.states
            .retain(|id, _| probes.iter().any(|p| p.id == *id));
        let mut active = vec![];
        let mut ready = vec![];
        for p in probes {
            let level = p.level();
            let e = self.states.entry(p.id.clone()).or_default();
            if level == 0 {
                e.since = None;
                e.sent = 0;
                continue;
            }
            let duration = (t - *e.since.get_or_insert(t)).as_secs();
            if level == 1 && duration < 10 {
                continue;
            }
            active.push(p);
            if muted || quiet && level == 1 || e.sent >= level {
                continue;
            }
            if e.last_level >= level
                && e.last
                    .is_some_and(|last| (t - last).as_secs() < cooldown * 60)
            {
                continue;
            }
            e.sent = level;
            e.last = Some(t);
            e.last_level = level;
            ready.push(p);
        }
        self.current = summary(active);
        summary(ready)
    }
}
fn summary(list: Vec<&Probe>) -> Option<(u8, String)> {
    let p = list
        .iter()
        .max_by(|a, b| a.level().cmp(&b.level()).then(a.value.total_cmp(&b.value)))?;
    let mut msg = p.message();
    if list.len() > 1 {
        msg.push_str(&format!(" +{} more", list.len() - 1))
    }
    Some((p.level(), msg))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn cpu(v: f64) -> Probe {
        Probe::new("cpu".into(), "CPU".into(), v, 85., Some(80.), Some(100.))
    }
    #[test]
    fn sustained_heat_and_critical_escalation() {
        let mut h = Heat::default();
        let t = Instant::now();
        let mut tick = |s, v, q, m| h.sample(&[cpu(v)], t + Duration::from_secs(s), q, m, 5);
        assert!(tick(0, 81., false, false).is_none());
        assert!(tick(10, 85., true, false).is_none());
        assert_eq!(tick(11, 85., false, false).unwrap().0, 1);
        assert!(tick(12, 93., false, false).is_none());
        assert!(tick(13, 101., true, true).is_none());
        assert_eq!(tick(14, 100., true, false).unwrap().0, 2);
        assert!(tick(15, 70., false, false).is_none());
        assert!(tick(16, 101., false, false).is_none());
        assert!(h.current.is_some());
    }
    #[test]
    fn missing_and_invalid_limits() {
        let mut h = Heat::default();
        let t = Instant::now();
        let p = Probe::new(
            "disk".into(),
            "SSD".into(),
            77.,
            75.,
            Some(65261.),
            Some(0.),
        );
        assert_eq!(p.warning, 75.);
        assert_eq!(p.critical, None);
        for (s, probes) in [
            (0, vec![p.clone()]),
            (10, vec![]),
            (20, vec![p.clone()]),
            (30, vec![cpu(85.)]),
        ] {
            assert!(h
                .sample(&probes, t + Duration::from_secs(s), false, false, 5)
                .is_none());
        }
    }
}
