use crate::engine::Task;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Instant,
};

pub static INTERVAL: AtomicU64 = AtomicU64::new(2500);
pub const METRICS: [&str; 5] = [
    "CPU usage",
    "Memory usage",
    "GPU memory",
    "CPU temperature",
    "GPU temperature",
];
pub const UNITS: [&str; 5] = ["%", "%", "%", " °C", " °C"];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    pub enabled: bool,
    pub limit: u64,
    pub seconds: u64,
    pub critical: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub rules: [Rule; 5],
    pub cooldown: u64,
    pub horizon: u64,
    pub interval: u64,
    pub quiet: bool,
    pub heat: bool,
    pub apps: Vec<(String, f64)>,
    pub excluded: Vec<String>,
    pub games: Vec<String>,
    pub app_seconds: u64,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            rules: [90, 85, 90, 85, 80].map(|limit| Rule {
                limit,
                seconds: 30,
                enabled: false,
                critical: false,
            }),
            cooldown: 5,
            horizon: 3,
            interval: 2500,
            quiet: false,
            heat: true,
            apps: vec![],
            excluded: vec![],
            games: vec![],
            app_seconds: 30,
        }
    }
}
fn names(input: &str) -> Result<Vec<String>, String> {
    if input.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for s in input.split(',') {
        let n = s.trim().to_ascii_lowercase();
        if n.is_empty()
            || n.len() > 15
            || n.contains('=')
            || n.chars().any(char::is_control)
            || out.contains(&n)
            || out.len() >= 32
        {
            return Err("Use up to 32 unique process names, each 1–15 bytes.".into());
        }
        out.push(n)
    }
    Ok(out)
}
fn path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".config"))
                .filter(|p| p.is_absolute())
        })?;
    Some(dir.join("pulse-guard/settings-v1"))
}
impl Settings {
    pub fn app_text(&self) -> String {
        self.apps
            .iter()
            .map(|(name, n)| format!("{name}={n}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn lists(&mut self, apps: &str, excluded: &str, games: &str) -> Result<(), String> {
        self.games = names(games)?;
        self.excluded = names(excluded)?;
        let mut parsed = vec![];
        if !apps.trim().is_empty() {
            for item in apps.split(',') {
                let err = "Enter unique app limits in GiB, e.g. chrome=6, firefox=4";
                let (name, value) = item.split_once('=').ok_or(err)?;
                let name = names(name)?.pop().ok_or(err)?;
                let n = value.trim().parse::<f64>().map_err(|_| err)?;
                if !(0.01..=65536.).contains(&n)
                    || parsed.iter().any(|(s, _)| s == &name)
                    || parsed.len() >= 32
                {
                    return Err(err.into());
                }
                parsed.push((name, n));
            }
        }
        self.apps = parsed;
        Ok(())
    }
    pub fn ignores(&self, name: &str) -> bool {
        self.excluded.iter().any(|s| s.eq_ignore_ascii_case(name))
    }
    pub fn silent(&self, tasks: &[Task]) -> bool {
        self.quiet
            || self
                .games
                .iter()
                .any(|s| tasks.iter().any(|p| s.eq_ignore_ascii_case(&p.name)))
    }
    pub fn activate(&self) {
        INTERVAL.store(self.interval, Ordering::Relaxed);
    }
    fn encode(&self) -> String {
        let mut out = format!(
            "{} {} {} {} {}\n",
            self.cooldown, self.horizon, self.interval, self.quiet, self.app_seconds
        );
        for r in self.rules {
            out.push_str(&format!(
                "{} {} {} {}\n",
                r.enabled, r.limit, r.seconds, r.critical
            ))
        }
        format!(
            "{out}{}\n{}\n{}\n{}\n",
            self.app_text(),
            self.excluded.join(", "),
            self.games.join(", "),
            self.heat
        )
    }
    fn parse(raw: &str) -> Option<Self> {
        let mut lines = raw.lines();
        let [cool, horizon, interval, quiet, duration]: [&str; 5] = lines
            .next()?
            .split_whitespace()
            .collect::<Vec<_>>()
            .try_into()
            .ok()?;
        let mut s = Self {
            cooldown: cool.parse().ok()?,
            horizon: horizon.parse().ok()?,
            interval: interval.parse().ok()?,
            quiet: quiet.parse().ok()?,
            app_seconds: duration.parse().ok()?,
            ..Self::default()
        };
        if !(1..=120).contains(&s.cooldown)
            || !(1..=10).contains(&s.horizon)
            || !(1000..=3500).contains(&s.interval)
            || !(1..=600).contains(&s.app_seconds)
        {
            return None;
        }
        for (i, r) in s.rules.iter_mut().enumerate() {
            let [on, limit, secs, critical]: [&str; 4] = lines
                .next()?
                .split_whitespace()
                .collect::<Vec<_>>()
                .try_into()
                .ok()?;
            *r = Rule {
                enabled: on.parse().ok()?,
                limit: limit.parse().ok()?,
                seconds: secs.parse().ok()?,
                critical: critical.parse().ok()?,
            };
            if !(1..=600).contains(&r.seconds)
                || !(1..=if i < 3 { 100 } else { 120 }).contains(&r.limit)
            {
                return None;
            }
        }
        s.lists(lines.next()?, lines.next()?, lines.next()?).ok()?;
        if let Some(heat) = lines.next() {
            s.heat = heat.parse().ok()?;
        }
        lines.next().is_none().then_some(s)
    }
    pub fn load() -> Option<Self> {
        match fs::read_to_string(path()?) {
            Ok(raw) => Self::parse(&raw),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Self::default()),
            _ => None,
        }
    }
    pub fn save(&self) -> Result<(), String> {
        self.write(&path().ok_or("No configuration directory available.")?)
            .map_err(|e| format!("Could not save settings. {e}"))
    }
    fn write(&self, path: &Path) -> std::io::Result<()> {
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = f
            .write_all(self.encode().as_bytes())
            .and_then(|_| f.sync_all())
            .and_then(|_| fs::rename(&tmp, path));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

#[derive(Default)]
pub struct Timer {
    since: Option<Instant>,
    last: Option<Instant>,
    sent: bool,
}
impl Timer {
    fn fires(
        &mut self,
        t: Instant,
        over: bool,
        seconds: u64,
        cooldown: u64,
        allowed: bool,
    ) -> bool {
        if !over {
            self.since = None;
            self.sent = false;
            return false;
        }
        let elapsed = (t - *self.since.get_or_insert(t)).as_secs();
        if !allowed
            || self.sent
            || elapsed < seconds
            || self.last.is_some_and(|a| (t - a).as_secs() < cooldown * 60)
        {
            return false;
        }
        self.sent = true;
        self.last = Some(t);
        true
    }
}
#[derive(Default)]
pub struct Monitor {
    timers: Vec<Timer>,
}
impl Monitor {
    pub fn gap(&mut self) {
        for timer in &mut self.timers {
            timer.since = None
        }
    }
    pub fn check(
        &mut self,
        s: &Settings,
        t: Instant,
        values: [Option<f64>; 5],
        fresh: bool,
        tasks: &[Task],
        quiet: bool,
        muted: bool,
    ) -> Vec<(bool, String)> {
        self.timers.resize_with(5 + s.apps.len(), Timer::default);
        let mut alerts = vec![];
        for (i, r) in s.rules.iter().enumerate() {
            if i >= 2 && !fresh {
                continue;
            }
            let value = values[i];
            let over = r.enabled && value.is_some_and(|v| v >= r.limit as f64);
            if self.timers[i].fires(
                t,
                over,
                r.seconds,
                s.cooldown,
                !muted && (!quiet || r.critical),
            ) {
                alerts.push((
                    r.critical,
                    format!(
                        "{} at {:.1}{} · at or above limit for {} s",
                        METRICS[i],
                        value.unwrap(),
                        UNITS[i],
                        r.seconds
                    ),
                ));
            }
        }
        for (i, (name, limit)) in s.apps.iter().enumerate() {
            if s.ignores(name) {
                continue;
            }
            let gib = tasks
                .iter()
                .filter(|p| name.eq_ignore_ascii_case(&p.name))
                .filter_map(|p| p.values[1])
                .sum::<f64>()
                / 1073741824.;
            if self.timers[5 + i].fires(
                t,
                gib >= *limit,
                s.app_seconds,
                s.cooldown,
                !quiet && !muted,
            ) {
                let advice = match name.as_str() {
                    "chrome" | "chromium" | "firefox" | "brave" => "Review unused tabs.",
                    _ => "Review memory use.",
                };
                alerts.push((false, format!("{name} uses ~{gib:.2} GiB RSS. {advice}")));
            }
        }
        alerts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn settings_roundtrip_and_invalid_input() {
        let mut s = Settings::default();
        assert_eq!(Settings::parse(&s.encode()), Some(s.clone()));
        assert_eq!(
            Settings::parse(s.encode().strip_suffix("true\n").unwrap()),
            Some(s.clone())
        );
        s.heat = false;
        assert!(s.rules.iter().all(|r| !r.enabled));
        s.lists("CHROME=6, firefox=2.5", "code, blender", "dota2")
            .unwrap();
        s.rules[4].critical = true;
        s.rules[4].enabled = true;
        s.interval = 3000;
        s.quiet = true;
        let dir = std::env::temp_dir().join(format!("pulse-settings-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("settings");
        Settings::default().write(&file).unwrap();
        s.write(&file).unwrap();
        assert_eq!(
            Settings::parse(&fs::read_to_string(&file).unwrap()),
            Some(s.clone())
        );
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
        assert!(Settings::parse(&s.encode().replace("3000", "0")).is_none());
        assert!(Settings::parse("incomplete").is_none());
        for bad in [
            "chrome=NaN",
            "app=-1",
            "=2",
            "app=1, APP=2",
            "firefox",
            "app=inf",
        ] {
            assert!(s.lists(bad, "", "").is_err());
        }
    }
    #[test]
    fn duration_recovery_and_cooldown() {
        let mut timer = Timer::default();
        let start = Instant::now();
        let mut tick = |sec, over| timer.fires(start + Duration::from_secs(sec), over, 30, 1, true);
        assert!(!tick(0, true));
        assert!(!tick(29, true));
        assert!(tick(30, true));
        assert!(!tick(31, false));
        assert!(!tick(32, true));
        assert!(!tick(62, true));
        assert!(tick(90, true));
        assert!(!tick(240, true));
    }
    #[test]
    fn critical_bypasses_quiet_but_respects_mute() {
        let mut s = Settings::default();
        s.rules[1].enabled = true;
        s.rules[3].enabled = true;
        s.rules[3].critical = true;
        let mut m = Monitor::default();
        let t = Instant::now();
        let mut tick = |sec, quiet, muted| {
            m.check(
                &s,
                t + Duration::from_secs(sec),
                [None, Some(85.), None, Some(91.), None],
                true,
                &[],
                quiet,
                muted,
            )
        };
        assert!(tick(0, true, false).is_empty());
        assert!(tick(30, true, true).is_empty());
        let a = tick(31, true, false);
        assert_eq!(a.len(), 1);
        assert!(a[0].0);
        let a = tick(32, false, false);
        assert_eq!(a.len(), 1);
        assert!(!a[0].0);
    }
    #[test]
    fn missing_and_cached_sensors_and_gaps() {
        let mut s = Settings::default();
        s.rules[4].enabled = true;
        let mut m = Monitor::default();
        let t = Instant::now();
        let tick = |m: &mut Monitor, sec, v, fresh| {
            m.check(
                &s,
                t + Duration::from_secs(sec),
                [None, None, None, None, v],
                fresh,
                &[],
                false,
                false,
            )
        };
        let hot = Some(90.);
        assert!(tick(&mut m, 0, hot, true).is_empty());
        assert!(tick(&mut m, 30, hot, false).is_empty());
        assert!(tick(&mut m, 40, None, true).is_empty());
        assert!(tick(&mut m, 60, hot, true).is_empty());
        m.gap();
        assert!(tick(&mut m, 100, hot, true).is_empty());
        assert_eq!(tick(&mut m, 140, hot, true).len(), 1);
    }
    #[test]
    fn app_grouping_exclusion_and_automatic_quiet() {
        let mut s = Settings::default();
        s.lists("chrome=6, code=2", "Code", "dota2").unwrap();
        let tasks = ["Chrome", "chrome", "code", "DOTA2"]
            .into_iter()
            .enumerate()
            .map(|(pid, name)| Task {
                pid: pid as u32,
                start: 1,
                name: name.into(),
                values: [None, Some(3. * 1073741824.), None],
            })
            .collect::<Vec<_>>();
        let mut m = Monitor::default();
        let t = Instant::now();
        let mut tick = |sec, count| {
            let rows = &tasks[..count];
            m.check(
                &s,
                t + Duration::from_secs(sec),
                [None; 5],
                false,
                rows,
                s.silent(rows),
                false,
            )
        };
        assert!(tick(0, 4).is_empty());
        assert!(tick(30, 4).is_empty());
        let alerts = tick(31, 3);
        assert_eq!(alerts.len(), 1);
        assert!(alerts[0].1.contains("unused tabs"));
    }
}
