// Pulse Guard uses available memory, blocked time and process deltas.
// A score is an ordinal severity, never a probability.
use crate::engine::{pct, size, Frame, Task, Value};
use std::{
    collections::{HashMap, VecDeque},
    process::Command,
    time::Instant,
};

const MIB: f64 = 1048576.;
pub fn pressure(s: &str) -> Value {
    s.lines()
        .find(|l| l.starts_with("some "))?
        .split_whitespace()
        .find_map(|x| x.strip_prefix("avg10=")?.parse::<f64>().ok())
        .filter(|v| (0.0..=100.0).contains(v))
}
pub fn level(n: u8) -> &'static str {
    match n {
        0..=29 => "Healthy",
        30..=49 => "Elevated",
        50..=69 => "Warning",
        70..=89 => "High risk",
        _ => "Critical",
    }
}

#[derive(Default)]
struct Trend(VecDeque<(Instant, f64)>);
impl Trend {
    // Median of slopes between separated samples resists isolated spikes.
    fn add(&mut self, t: Instant, v: f64) -> Value {
        if self.0.back().is_some_and(|p| (t - p.0).as_secs() > 8) {
            self.0.clear()
        }
        if self.0.back().map_or(true, |p| (t - p.0).as_secs() >= 5) {
            self.0.push_back((t, v));
        }
        while self.0.len() > 13 {
            self.0.pop_front();
        }
        if self.0.len() < 7 {
            return None;
        }
        let mut slopes = vec![];
        for (k, &(a, x)) in self.0.iter().enumerate() {
            for &(b, y) in self.0.iter().skip(k + 3) {
                slopes.push((x - y) / (b - a).as_secs_f64());
            }
        }
        slopes.sort_unstable_by(f64::total_cmp);
        let median = slopes[slopes.len() / 2];
        let drops = self
            .0
            .iter()
            .zip(self.0.iter().skip(1))
            .filter(|(a, b)| a.1 - b.1 > median * 1.5)
            .count();
        let recent = self.0[self.0.len() - 4].1 - v;
        if median > 0.
            && (drops < 3
                || recent < median * 5.
                || slopes.iter().filter(|s| **s > 0.).count() * 4 < slopes.len() * 3)
        {
            return Some(0.);
        }
        Some(median)
    }
}
fn forecast(available: f64, total: f64, loss: Value, horizon: u64) -> Value {
    let reserve = (total * 0.07).max(256. * MIB);
    let speed = loss.filter(|s| *s > 2. * MIB)?;
    let seconds = (available - reserve) / speed;
    (seconds > 0. && seconds <= horizon as f64 * 60.).then_some(seconds)
}
fn severity(ram: Value, psi: [Value; 3], cpu: Value, gpu: Value, eta: Value) -> [u8; 4] {
    let [mem, queue, io] = psi.map(|v| v.unwrap_or_default());
    let free = ram.unwrap_or(100.);
    let m = if mem >= 15. || free < 2. && mem >= 2. {
        95
    } else if mem >= 5. || free < 4. && mem >= 0.5 || eta.is_some_and(|s| s <= 60.) || free < 2. {
        80
    } else if mem >= 1. || free < 7. || eta.is_some() {
        55
    } else if free < 15. || mem >= 0.2 {
        35
    } else {
        10
    };
    let c = if queue >= 25. && cpu.unwrap_or_default() >= 90. {
        75
    } else if queue >= 10. {
        50
    } else if queue >= 3. {
        30
    } else {
        10
    };
    let d = if io >= 30. {
        75
    } else if io >= 10. {
        55
    } else if io >= 3. {
        30
    } else {
        10
    };
    let g = match gpu {
        Some(n) if n >= 98. => 60,
        Some(n) if n >= 90. => 35,
        Some(_) => 10,
        None => 0,
    };
    [m, c, d, g]
}

#[derive(Default)]
struct Gate {
    since: Option<Instant>,
    last: Option<Instant>,
    recovery: Option<Instant>,
    sent: bool,
}
impl Gate {
    fn check(&mut self, t: Instant, n: u8, enabled: bool, cooldown: u64) -> bool {
        if n < 70 {
            self.since = None;
            if n < 50 {
                if (t - *self.recovery.get_or_insert(t)).as_secs() >= 20 {
                    self.sent = false
                }
            } else {
                self.recovery = None
            }
            return false;
        }
        self.recovery = None;
        if (t - *self.since.get_or_insert(t)).as_secs() < 10
            || !enabled
            || self.sent
            || self
                .last
                .is_some_and(|prev| (t - prev).as_secs() < cooldown * 60)
        {
            return false;
        }
        self.last = Some(t);
        self.sent = true;
        true
    }
}
type Usage = HashMap<(u32, u64), f64>;
fn growth(
    tasks: &[Task],
    base: &Usage,
    settings: &crate::settings::Settings,
) -> Option<(String, f64)> {
    tasks
        .iter()
        .filter(|p| !settings.ignores(&p.name))
        .filter_map(|p| Some((p.name.clone(), p.values[1]? - base.get(&(p.pid, p.start))?)))
        .filter(|(_, delta)| *delta > 64. * MIB)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}
#[derive(Default)]
pub struct Guard {
    trend: Trend,
    base: VecDeque<(Instant, Usage)>,
    gate: Gate,
    pub settings: crate::settings::Settings,
    pub invalid_settings: bool,
    pub quiet: bool,
    rules: crate::settings::Monitor,
    pub heat: crate::thermal::Heat,
    pub score: u8,
    pub scores: [u8; 4],
    pub reason: String,
    pub advice: String,
    pub trend_text: String,
    pub process: String,
    pub readings: [String; 4],
    pub events: VecDeque<String>,
    pub muted: bool,
    pub focus: usize,
    pub missing: bool,
    prev: Option<(u8, usize)>,
    pub alert_failed: bool,
}
impl Guard {
    pub fn configure(&mut self, settings: crate::settings::Settings) {
        settings.activate();
        if self.settings.rules != settings.rules
            || self.settings.apps != settings.apps
            || self.settings.app_seconds != settings.app_seconds
            || self.settings.excluded != settings.excluded
        {
            self.rules = Default::default();
        }
        if !settings.heat {
            self.heat = Default::default()
        }
        self.invalid_settings = false;
        self.settings = settings;
    }
    pub fn update(&mut self, f: &Frame, time: &str) {
        let t = f.at;
        if f.gap {
            self.heat = Default::default();
            self.rules.gap();
            self.base.clear();
            self.trend.0.clear();
            self.gate.since = None;
            self.gate.recovery = None
        }
        let total = f.limits[0];
        let available = total.zip(f.charts[1][0]).map(|(a, b)| a - b);
        let loss = available.and_then(|a| self.trend.add(t, a));
        let reserve = total.map(|n| (0.07 * n).max(256. * MIB));
        let below = available.zip(reserve).is_some_and(|(v, r)| v <= r);
        let eta = if below && loss.is_some_and(|n| n > 2. * MIB) {
            Some(0.)
        } else {
            available
                .zip(total)
                .and_then(|(a, b)| forecast(a, b, loss, self.settings.horizon))
        };
        self.trend_text = match (available, eta, loss) {
            (None, _, _) => "Memory data unavailable".into(),
            _ if below => format!("Available RAM is below the {} reserve.", size(reserve)),
            (_, Some(sec), Some(speed)) => format!(
                "At −{}/min, RAM could reach {} in ~{:.0} s.",
                size(Some(speed * 60.)),
                size(reserve),
                sec.ceil()
            ),
            (_, _, None) => "Learning your memory trend for 30 seconds…".into(),
            (_, _, _) => "No rapid drop toward the memory reserve detected.".into(),
        };
        let gpu = f.charts[4][1]
            .zip(f.limits[2])
            .filter(|p| p.1 > 0.)
            .map(|(a, b)| 100. * a / b);
        let free = f.values[1].map(|v| 100. - v);
        self.scores = severity(free, f.psi, f.values[0], gpu, eta);
        self.missing = free.is_none() || f.psi.iter().any(Option::is_none);
        self.readings = [
            format!("{} available", size(available)),
            format!("{} waiting", pct(f.psi[1])),
            format!("{} stalled", pct(f.psi[2])),
            format!("{} VRAM", pct(gpu)),
        ];
        self.score = *self.scores.iter().max().unwrap();
        self.focus = self.scores.iter().position(|s| *s == self.score).unwrap();
        if self
            .base
            .back()
            .map_or(true, |(p, _)| (t - *p).as_secs() >= 10)
        {
            self.base.push_back((
                t,
                f.tasks
                    .iter()
                    .filter_map(|p| Some(((p.pid, p.start), p.values[1]?)))
                    .collect(),
            ));
            while self.base.len() > 6 {
                self.base.pop_front();
            }
        }
        let (start, base) = self.base.front().unwrap();
        let age = (t - *start).as_secs();
        let rising = growth(&f.tasks, base, &self.settings);
        let top = |k: usize| {
            f.tasks
                .iter()
                .filter(|p| !self.settings.ignores(&p.name))
                .filter(|p| p.values[k].is_some_and(|x| x > 0.))
                .max_by(|a, b| a.values[k].partial_cmp(&b.values[k]).unwrap())
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "No visible activity".into())
        };
        let primary = match self.focus {
            0 => rising
                .as_ref()
                .map(|p| p.0.clone())
                .unwrap_or_else(|| top(1)),
            1 => top(0),
            2 => top(2),
            _ => String::new(),
        };
        self.process = match self.focus {
            0 => {
                if let Some((name, n)) = rising {
                    format!(
                        "{name} grew by {} in {age} s (resident memory).",
                        size(Some(n))
                    )
                } else {
                    format!("Largest resident process  ·  {primary}")
                }
            }
            1 => format!("Highest CPU share  ·  {primary}"),
            2 => format!("Most visible disk activity  ·  {primary}"),
            _ => "Individual GPU process usage is unavailable.".into(),
        };
        let browser = ["chrome", "chromium", "firefox", "brave"]
            .iter()
            .any(|x| primary.to_lowercase().contains(x));
        let reason = match self.focus {
            0 => format!(
                "{} available   ·   {} memory stall time",
                size(available),
                pct(f.psi[0])
            ),
            1 => format!(
                "{} CPU usage   ·   {} waiting for CPU",
                pct(f.values[0]),
                pct(f.psi[1])
            ),
            2 => format!("{} waiting for disk I/O", pct(f.psi[2])),
            _ => format!("{} of dedicated graphics memory in use", pct(gpu)),
        };
        self.reason = reason;
        self.advice = if self.score < 30 {
            if self.missing {
                "Some readings are missing. Check Hardware."
            } else {
                "No action needed. Keep working."
            }
        } else {
            match self.focus {
                0 if browser => "Review unused browser tabs. Save work before closing them.",
                0 => "Review memory-heavy apps. Save work before closing unused ones.",
                1 => "Pause a background build or other CPU-heavy work if you need responsiveness.",
                2 => "Pause large transfers and check for apps writing to disk.",
                _ => "Reduce graphics settings or pause an unused GPU workload.",
            }
        }
        .into();
        let class = (
            match self.score {
                0..=29 => 0,
                30..=49 => 1,
                50..=69 => 2,
                70..=89 => 3,
                _ => 4,
            },
            self.focus,
        );
        if self.prev != Some(class) {
            self.events.push_front(format!(
                "{time}     {}    ·    {}",
                level(self.score),
                self.reason
            ));
            self.events.truncate(20);
            self.prev = Some(class);
        }
        self.quiet = self.settings.silent(&f.tasks);
        let alerts = self.rules.check(
            &self.settings,
            t,
            [
                f.values[0],
                f.values[1],
                gpu,
                f.temperatures[0],
                f.temperatures[1],
            ],
            f.fresh_sensors,
            &f.tasks,
            self.quiet,
            self.muted,
        );
        if !alerts.is_empty() {
            let critical = alerts.iter().any(|a| a.0);
            let messages: Vec<_> = alerts
                .into_iter()
                .map(|(urgent, msg)| {
                    let msg = if urgent {
                        format!("Critical · {msg}")
                    } else {
                        msg
                    };
                    self.events.push_front(format!("{time}     {msg}"));
                    msg
                })
                .collect();
            self.events.truncate(20);
            self.alert_failed = send(
                if critical {
                    "Critical · Custom rules"
                } else {
                    "Pulse Guard · Custom rules"
                },
                &messages.join("\n"),
                3,
                critical,
            )
            .is_err();
        }
        if self.gate.check(
            t,
            self.score,
            !self.muted && (!self.quiet || self.score >= 90),
            self.settings.cooldown,
        ) {
            let body = if self.focus == 0 && eta.is_some() {
                format!("{} {}", self.trend_text, self.advice)
            } else {
                self.advice.clone()
            };
            self.alert_failed = send(
                &format!("{}  ·  {}", level(self.score), self.reason),
                &body,
                if self.focus == 0 && std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("x11") {
                    5
                } else {
                    3
                },
                self.score >= 90,
            )
            .is_err();
        }
        if self.settings.heat && f.fresh_sensors {
            if let Some((level, detail)) =
                self.heat
                    .sample(&f.probes, t, self.quiet, self.muted, self.settings.cooldown)
            {
                let title = if level == 2 {
                    "Critical temperature"
                } else {
                    "High temperature"
                };
                self.events
                    .push_front(format!("{time}     {title} · {detail}"));
                self.events.truncate(20);
                self.alert_failed = send(
                    title,
                    &format!("{detail}\nReduce heavy work and check cooling."),
                    2,
                    level == 2,
                )
                .is_err();
            }
        }
        if let Some((level, detail)) = &self.heat.current {
            self.score = self.score.max(if *level == 2 { 95 } else { 65 });
            self.reason = detail.clone();
            self.advice =
                "Reduce heavy work and check cooling. Review the sensors in Hardware.".into();
            self.process = "Temperature alerts use fresh sensor readings.".into();
        }
    }
}
pub static NOTIFICATION_VIEW: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
pub fn notify(title: &str, body: &str) -> std::io::Result<()> {
    notify_action(title, body, 0)
}
pub fn notify_action(title: &str, body: &str, view: usize) -> std::io::Result<()> {
    send(title, body, view, false)
}
fn send(title: &str, body: &str, view: usize, critical: bool) -> std::io::Result<()> {
    let mut cmd = Command::new("/usr/bin/notify-send");
    if critical {
        cmd.args(["-u", "critical"]);
    }
    cmd.args([
        "-a",
        "Pulse Guard",
        "-i",
        "utilities-system-monitor",
        "-t",
        "10000",
    ]);
    if view != 0 {
        cmd.args([
            "-A",
            match view {
                2 => "open=View hardware",
                5 => "open=Review windows",
                4 => "open=View update",
                _ => "open=Open Guard",
            },
        ]);
    }
    let child = cmd
        .args(["--", title, body])
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    std::thread::spawn(move || {
        if let Ok(out) = child.wait_with_output() {
            if out.status.success() && out.stdout == b"open\n" {
                NOTIFICATION_VIEW.store(view, std::sync::atomic::Ordering::Relaxed)
            } else if !out.status.success() {
                eprintln!("Desktop notification could not be delivered")
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn psi_parsing() {
        assert_eq!(
            pressure("some avg10=2.31 avg60=0.00\nfull avg10=1.11"),
            Some(2.31)
        );
        assert_eq!(pressure("full avg10=1"), None);
        assert_eq!(pressure("some avg10=NaN"), None)
    }
    #[test]
    fn gradual_loss() {
        let mut trend = Trend::default();
        let t = Instant::now();
        let mut loss = None;
        for i in 0..=12 {
            loss = trend.add(
                t + Duration::from_secs(i * 5),
                (3200. - i as f64 * 100. + if i == 3 { 1200. } else { 0. }) * MIB,
            )
        }
        assert_eq!(loss, Some(20. * MIB));
        assert!((forecast(2000. * MIB, 16000. * MIB, loss, 3).unwrap() - 44.).abs() < 0.01);
    }
    #[test]
    fn one_drop_is_not_a_trend() {
        let mut trend = Trend::default();
        let t = Instant::now();
        for i in 0..=12 {
            let v = if i >= 4 { 1000. } else { 3000. };
            let lost = trend.add(t + Duration::from_secs(i * 5), v * MIB);
            assert_eq!(forecast(v * MIB, 12000. * MIB, lost, 3), None)
        }
    }
    #[test]
    fn busy_is_not_stalled() {
        assert_eq!(
            severity(Some(30.), [Some(0.); 3], Some(100.), Some(30.), None),
            [10; 4]
        );
        assert!(severity(Some(2.), [Some(10.); 3], None, None, None)[0] >= 70)
    }
    #[test]
    fn sustained_alert_and_recovery() {
        let mut gate = Gate::default();
        let start = Instant::now();
        let mut tick = |s, n, on| gate.check(start + Duration::from_secs(s), n, on, 5);
        assert!(!tick(0, 80, true));
        assert!(!tick(8, 10, true));
        assert!(!tick(9, 80, true));
        assert!(!tick(20, 80, false));
        assert!(tick(21, 80, true));
        assert!(!tick(40, 80, true));
        assert!(!tick(41, 20, true));
        assert!(!tick(65, 20, true));
        assert!(!tick(66, 80, true));
        assert!(!tick(77, 80, true));
        assert!(tick(322, 80, true));
        assert!(!tick(800, 80, true));
    }
    #[test]
    fn pid_reuse() {
        let t = Task {
            pid: 3,
            start: 2,
            name: "test".into(),
            values: [None, Some(300. * MIB), None],
        };
        assert!(growth(
            &[t.clone()],
            &HashMap::from([((3, 1), 0.)]),
            &Default::default()
        )
        .is_none());
        assert!(growth(&[t], &HashMap::from([((3, 2), 0.)]), &Default::default()).is_some())
    }
}
