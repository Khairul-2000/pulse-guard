//! Portable monitoring model and decision engine. No UI or native calls.
#![forbid(unsafe_code)]
pub mod engine;
pub mod guard;
pub mod settings;
pub mod thermal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Foreground,
    Background,
}

/// CPU shares are percentages of the whole machine. Memory is bytes and
/// traffic is bytes per second. Missing or warming-up readings stay None.
pub trait Collector: Send {
    fn sample(&mut self, mode: Mode) -> engine::Frame;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    Guard,
    MemoryRelief,
    Hardware,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Alert {
    pub title: String,
    pub body: String,
    pub destination: Destination,
    pub critical: bool,
}
impl Alert {
    fn new(title: &str, body: &str, destination: Destination, critical: bool) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            destination,
            critical,
        }
    }
}

/// Convert cumulative CPU counters into a sample. Discard stale baselines
/// across long pauses, resets, wraparound and the first observation.
#[derive(Default)]
pub struct CpuTicks(Option<(std::time::Instant, u64, u64)>);
impl CpuTicks {
    pub fn record(&mut self, frame: &mut engine::Frame, total: u64, idle: u64) {
        let old = self.0.replace((frame.at, total, idle));
        let Some((at, previous, previous_idle)) = old else {
            return;
        };
        frame.gap = frame.at.saturating_duration_since(at) > std::time::Duration::from_secs(4);
        if frame.gap {
            return;
        }
        let Some(dt) = total.checked_sub(previous).filter(|v| *v > 0) else {
            return;
        };
        let Some(rest) = idle.checked_sub(previous_idle).filter(|v| *v <= dt) else {
            return;
        };
        let cpu = Some(100. * (dt - rest) as f64 / dt as f64);
        frame.values[0] = cpu;
        frame.charts[0][0] = cpu;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use engine::Frame;
    use std::time::Duration;
    #[test]
    fn counters_warm_up_and_reset() {
        let mut ticks = CpuTicks::default();
        let start = std::time::Instant::now();
        for (s, total, idle, expected) in [
            (0, 100, 25, None),
            (1, 200, 50, Some(75.)),
            (2, 200, 50, None),
            (3, 90, 10, None),
            (9, 100, 20, None),
            (10, 120, 40, Some(0.)),
        ] {
            let mut f = Frame::empty();
            f.at = start + Duration::from_secs(s);
            ticks.record(&mut f, total, idle);
            assert_eq!(f.values[0], expected);
            assert_eq!(f.charts[0][0], expected);
        }
    }
    #[test]
    fn headless_alerts_need_no_desktop() {
        let mut guard = guard::Guard::default();
        let mut f = Frame::empty();
        f.set_memory(10000, 100);
        assert!(guard.update(&f, "start").is_empty());
        f.at += Duration::from_secs(11);
        let alerts = guard.update(&f, "later");
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].destination, Destination::MemoryRelief);
        assert!(guard.missing);
        assert!(guard.update(&f, "same").is_empty());
    }
}

#[cfg(test)]
mod alert_contract {
    use super::{engine::Frame, guard::Guard, thermal::Probe, Destination};
    use std::time::Duration;
    #[test]
    fn custom_and_thermal_alerts_remain_distinct() {
        let mut guard = Guard::default();
        guard.settings.rules[0].enabled = true;
        guard.settings.rules[0].seconds = 5;
        let mut frame = Frame::empty();
        frame.values[0] = Some(95.);
        assert!(guard.update(&frame, "start").is_empty());
        frame.at += Duration::from_secs(6);
        frame.fresh_sensors = true;
        frame.probes.push(Probe::new(
            "cpu".into(),
            "CPU".into(),
            101.,
            85.,
            None,
            Some(100.),
        ));
        let alerts = guard.update(&frame, "hot");
        assert_eq!(alerts.len(), 2);
        assert!(alerts
            .iter()
            .any(|a| a.destination == Destination::Guard && !a.critical));
        assert!(alerts
            .iter()
            .any(|a| a.destination == Destination::Hardware && a.critical));
        assert!(guard.update(&frame, "repeat").is_empty());
    }
}
