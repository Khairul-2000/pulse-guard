use std::{
    collections::{HashSet, VecDeque},
    time::{Duration, Instant, SystemTime},
};
pub type Value = Option<f64>;
pub fn pct(v: Value) -> String {
    v.map_or("—".into(), |x| format!("{x:.1}%"))
}
pub fn size(v: Value) -> String {
    let Some(mut x) = v else { return "—".into() };
    for u in ["B", "KiB", "MiB", "GiB", "TiB"] {
        if x < 1024. || u == "TiB" {
            return format!("{x:.1} {u}");
        }
        x /= 1024.
    }
    unreachable!()
}
pub fn rate(v: Value) -> String {
    if v.is_none() {
        "—".into()
    } else {
        format!("{}/s", size(v))
    }
}
#[derive(Clone, Debug)]
pub struct Task {
    pub pid: u32,
    pub start: u64,
    pub name: String,
    pub values: [Value; 3],
}
#[derive(Clone)]
pub struct Frame {
    pub at: Instant,
    pub wall: SystemTime,
    pub values: [Value; 4],
    pub charts: [[Value; 2]; 5],
    pub cores: Vec<Value>,
    pub titles: [String; 5],
    pub stats: [[String; 4]; 5],
    pub limits: [Value; 3],
    pub devices: String,

    pub tasks: Vec<Task>,
    pub gap: bool,
    pub temperatures: [Value; 2],
    pub fresh_sensors: bool,
    pub probes: Vec<crate::thermal::Probe>,
    pub psi: [Value; 3],
}
impl Frame {
    fn compact(&mut self) {
        let mut keep = HashSet::new();
        for k in 0..3 {
            self.tasks
                .sort_unstable_by(|a, b| b.values[k].partial_cmp(&a.values[k]).unwrap());
            for t in self.tasks.iter().filter(|t| t.values[k].is_some()).take(10) {
                keep.insert((t.pid, t.start));
            }
        }
        self.tasks.retain(|t| keep.contains(&(t.pid, t.start)));
        self.tasks.shrink_to_fit();
        // Only live alert evaluation and the current dashboard read raw
        // probes. Historical temperatures and device reports stay intact.
        self.probes = Vec::new();
        self.devices.shrink_to_fit();
    }
}
#[derive(Default)]
pub struct History(pub VecDeque<Frame>);
impl History {
    pub fn push(&mut self, f: Frame) {
        while self.0.len() >= 301
            || self
                .0
                .front()
                .is_some_and(|a| f.at.duration_since(a.at) > Duration::from_secs(300))
        {
            self.0.pop_front();
        }
        if let Some(last) = self.0.back_mut() {
            last.compact()
        }
        self.0.push_back(f)
    }
}
impl Frame {
    /// Begin a partial sample with unavailable metrics, never invented zeroes.
    pub fn empty() -> Self {
        Self {
            at: Instant::now(),
            wall: SystemTime::now(),
            values: [None; 4],
            charts: Default::default(),
            cores: vec![],
            titles: Default::default(),
            stats: Default::default(),
            limits: [None; 3],
            devices: String::new(),
            tasks: vec![],
            gap: false,
            temperatures: [None; 2],
            fresh_sensors: false,
            probes: vec![],
            psi: [None; 3],
        }
    }
    /// Set both memory representations together. Ignore inconsistent counters.
    pub fn set_memory(&mut self, total: u64, available: u64) {
        if total == 0 || available > total {
            return;
        }
        let used = (total - available) as f64;
        self.limits[0] = Some(total as f64);
        self.charts[1][0] = Some(used);
        self.values[1] = Some(100. * used / total as f64);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_and_partial() {
        let mut f = Frame::empty();
        f.set_memory(0, 0);
        f.set_memory(2, 3);
        assert_eq!(f.values, [None; 4]);
        f.set_memory(1000, 250);
        assert_eq!(f.values[1], Some(75.));
        assert_eq!(f.charts[1][0], Some(750.));
        assert_eq!(f.psi, [None; 3]);
    }
    #[test]
    fn compact_preserves_historical_readings() {
        let mut history = History::default();
        let mut frame = Frame::empty();
        frame.temperatures[0] = Some(62.);
        frame.devices = "CPU 62°C".into();
        frame.probes.push(crate::thermal::Probe::new(
            "cpu".into(),
            "CPU".into(),
            62.,
            90.,
            None,
            None,
        ));
        history.push(frame.clone());
        history.push(frame);
        let past = &history.0[0];
        assert_eq!(past.temperatures[0], Some(62.));
        assert_eq!(past.devices, "CPU 62°C");
        assert_eq!(past.probes.capacity(), 0);
        assert_eq!(history.0[1].probes.len(), 1);
    }
    #[test]
    fn rolling_history() {
        let t = Instant::now();
        let frame = |sec| Frame {
            at: t + Duration::from_secs(sec),
            wall: SystemTime::now(),
            values: [None; 4],
            charts: Default::default(),
            cores: vec![],
            titles: Default::default(),
            stats: Default::default(),
            limits: Default::default(),
            devices: String::new(),

            gap: false,
            fresh_sensors: false,
            probes: vec![],
            temperatures: [None; 2],
            psi: [None; 3],
            tasks: (0..50)
                .map(|pid| Task {
                    pid,
                    start: 1,
                    name: String::new(),
                    values: [Some(pid as f64), Some(50. - pid as f64), None],
                })
                .collect(),
        };
        let mut h = History::default();
        h.push(frame(0));
        h.push(frame(1));
        assert_eq!(h.0[0].tasks.len(), 20);
        assert_eq!(h.0[1].tasks.len(), 50);
        h.push(frame(301));
        assert_eq!(h.0.len(), 2);
        assert_eq!(h.0[0].at, t + Duration::from_secs(1));
    }
}
