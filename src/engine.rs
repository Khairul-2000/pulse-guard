use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs,
    path::Path,
    process::Command,
    time::{Duration, Instant, SystemTime},
};
pub fn read(p: impl AsRef<Path>) -> String {
    fs::read_to_string(p).unwrap_or_default().trim().to_string()
}
pub fn names(p: &str) -> Vec<String> {
    let mut v: Vec<_> = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    v.sort();
    v
}
type Pair = (u64, u64);
type Counters = HashMap<String, Pair>;
fn fields(s: &str, a: usize, b: usize) -> Option<Pair> {
    let mut f = s.split_whitespace();
    Some((f.nth(a)?.parse().ok()?, f.nth(b - a - 1)?.parse().ok()?))
}
fn io(s: &str) -> Option<Pair> {
    let n = |key: &str| {
        s.lines()
            .find_map(|l| l.strip_prefix(key)?.trim().parse().ok())
    };
    Some((n("read_bytes:")?, n("write_bytes:")?))
}
fn cpu(s: &str) -> Option<Pair> {
    let v: Vec<u64> = s
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let total = v.iter().sum::<u64>();
    Some((total - v.get(3)? - v.get(4)?, total))
}
fn delta(now: Pair, old: Pair) -> Option<Pair> {
    Some((now.0.checked_sub(old.0)?, now.1.checked_sub(old.1)?))
}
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
struct RawTask {
    ticks: u64,
    bytes: Option<Pair>,
    rss: u64,
    name: String,
}
fn parse_task(s: &str) -> Option<(u64, RawTask)> {
    let (left, right) = s.rsplit_once(')')?;
    let mut fields = right.split_ascii_whitespace();
    let ticks = fields.nth(11)?.parse::<u64>().ok()? + fields.next()?.parse::<u64>().ok()?;
    let start = fields.nth(6)?.parse().ok()?;
    let rss = fields.nth(1)?.parse().ok()?;
    Some((
        start,
        RawTask {
            ticks,
            rss,
            name: left
                .split_once('(')?
                .1
                .replace(|c: char| c.is_control(), " "),
            bytes: None,
        },
    ))
}
#[derive(Default)]
struct Raw {
    cpu: Counters,
    net: Counters,
    disk: Counters,
    tasks: HashMap<(u32, u64), RawTask>,
}
impl Raw {
    fn collect() -> Self {
        let mut r = Self::default();
        for l in read("/proc/stat")
            .lines()
            .take_while(|l| l.starts_with("cpu"))
        {
            if let Some(p) = cpu(l) {
                r.cpu.insert(l.split_whitespace().next().unwrap().into(), p);
            }
        }
        for l in read("/proc/net/dev").lines() {
            if let Some((name, s)) = l.split_once(':') {
                if let Some(p) = fields(s, 0, 8) {
                    r.net.insert(name.trim().into(), p);
                }
            }
        }
        for d in names("/sys/block") {
            if Path::new(&format!("/sys/block/{d}/device")).exists() {
                if let Some(p) = fields(&read(format!("/sys/block/{d}/stat")), 2, 6) {
                    r.disk.insert(d, p);
                }
            }
        }
        // Each procfs stat/io record fits in a page. Reuse the buffer and
        // avoid metadata lookups and repeated reallocations for virtual files.
        use std::io::Read;
        let mut buf = [0u8; 4096];
        for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
            let id = entry.file_name();
            let Some(id) = id.to_str() else { continue };
            let Ok(pid) = id.parse::<u32>() else { continue };
            let mut path = format!("/proc/{pid}/stat");
            let Ok(n) = fs::File::open(&path).and_then(|mut f| f.read(&mut buf)) else {
                continue;
            };
            if let Some((start, mut t)) = parse_task(&String::from_utf8_lossy(&buf[..n])) {
                path.truncate(path.len() - 4);
                path.push_str("io");
                if let Ok(n) = fs::File::open(&path).and_then(|mut f| f.read(&mut buf)) {
                    t.bytes = std::str::from_utf8(&buf[..n]).ok().and_then(io);
                }
                r.tasks.insert((pid, start), t);
            }
        }
        r
    }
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
fn traffic(
    now: &Counters,
    old: &Counters,
    dt: f64,
    network: bool,
    info: &mut String,
) -> (Value, Value) {
    let mut sum = None;
    let mut keys: Vec<_> = now.keys().collect();
    keys.sort();
    for d in keys {
        let physical = !network || Path::new(&format!("/sys/class/net/{d}/device")).exists();
        let pair = old.get(d).and_then(|p| delta(now[d], *p));
        let factor = if network { 1. } else { 512. } / dt;
        let (a, b) = (
            pair.map(|x| x.0 as f64 * factor),
            pair.map(|x| x.1 as f64 * factor),
        );
        if let (true, Some(x), Some(y)) = (physical, a, b) {
            let (u, v) = sum.get_or_insert((0., 0.));
            *u += x;
            *v += y;
        }
        info.push_str(&format!(
            "{}{}     {}   /   {}\n",
            d,
            if physical {
                ""
            } else {
                "  (virtual, excluded)"
            },
            rate(a),
            rate(b)
        ));
    }
    sum.map_or((None, None), |(a, b)| (Some(a), Some(b)))
}
pub struct Sampler {
    prev: Raw,
    time: Option<Instant>,
    pages: f64,
    model: String,
    hardware: (String, crate::hardware::Sensors),
    updated: Option<Instant>,
}
impl Sampler {
    pub fn new() -> Self {
        let model = read("/proc/cpuinfo")
            .lines()
            .find_map(|l| {
                l.strip_prefix("model name")?
                    .split_once(':')
                    .map(|p| p.1.trim().to_owned())
            })
            .unwrap_or_default();
        let pages = Command::new("getconf")
            .arg("PAGESIZE")
            .output()
            .ok()
            .and_then(|v| String::from_utf8(v.stdout).ok()?.trim().parse().ok())
            .unwrap_or(4096.);
        Self {
            prev: Raw::default(),
            time: None,
            pages,
            model,
            hardware: Default::default(),
            updated: None,
        }
    }
    pub fn sample(&mut self) -> Frame {
        self.sample_mode(false)
    }
    pub fn sample_mode(&mut self, hidden: bool) -> Frame {
        let at = Instant::now();
        let wall = SystemTime::now();
        let dt = self.time.map_or(1., |t| (at - t).as_secs_f64()).max(0.001);
        let gap = dt > 4.;
        if gap {
            self.prev = Raw::default()
        }
        let r = Raw::collect();
        let old = &self.prev;
        let ticks = |k: &str| delta(*r.cpu.get(k)?, *old.cpu.get(k)?).filter(|p| p.1 > 0);
        let usage = |k: &str| ticks(k).map(|(a, b)| 100. * a as f64 / b as f64);
        let total = ticks("cpu");
        let mut devices = format!("PROCESSOR     {}\n", self.model);
        for i in 0..r.cpu.len().saturating_sub(1) {
            devices += &format!("CPU {i}  {}    ", pct(usage(&format!("cpu{i}"))));
            if i % 4 == 3 {
                devices.push('\n')
            }
        }
        let mem = read("/proc/meminfo");
        let field = |k: &str| {
            mem.lines().find_map(|l| {
                Some(
                    l.strip_prefix(k)?
                        .split_whitespace()
                        .next()?
                        .parse::<f64>()
                        .ok()?
                        * 1024.,
                )
            })
        };
        let ram = field("MemTotal:");
        let used = ram.zip(field("MemAvailable:")).map(|(t, a)| t - a);
        let swap = field("SwapTotal:");
        let sw = swap.zip(field("SwapFree:")).map(|(t, a)| t - a);
        devices += &format!(
            "\nSwap    {} / {}\n\nSTORAGE     Read / Write\n",
            size(sw),
            size(swap)
        );
        let (rd, wr) = traffic(&r.disk, &old.disk, dt, false, &mut devices);
        devices += "\nNETWORK     Receive / Send\n";
        let (rx, tx) = traffic(&r.net, &old.net, dt, true, &mut devices);
        let fresh_sensors = gap
            || self
                .updated
                .map_or(true, |t| (at - t).as_secs() >= if hidden { 20 } else { 3 });
        if fresh_sensors {
            self.hardware = crate::hardware::report();
            self.updated = Some(at)
        }
        devices = format!("{}\n\n{}", self.hardware.0, devices);
        let tasks: Vec<Task> = r
            .tasks
            .iter()
            .map(|(&(pid, start), t)| {
                let prior = old.tasks.get(&(pid, start));
                let cpu = prior.and_then(|p| {
                    Some(t.ticks.checked_sub(p.ticks)? as f64 * 100. / total?.1 as f64)
                });
                let bytes = prior
                    .and_then(|p| delta(t.bytes?, p.bytes?))
                    .map(|(a, b)| (a + b) as f64 / dt);
                Task {
                    pid,
                    start,
                    name: t.name.clone(),
                    values: [cpu, Some(t.rss as f64 * self.pages), bytes],
                }
            })
            .collect();
        let values = [
            usage("cpu"),
            used.zip(ram).map(|(u, t)| 100. * u / t),
            rd.zip(wr).map(|(a, b)| a + b),
            rx.zip(tx).map(|(a, b)| a + b),
        ];
        let sensors = self.hardware.1.clone();
        let cores: Vec<_> = (0..r.cpu.len().saturating_sub(1))
            .map(|i| usage(&format!("cpu{i}")))
            .collect();
        let mut physical: Vec<_> = r
            .net
            .keys()
            .filter(|d| Path::new(&format!("/sys/class/net/{d}/device")).exists())
            .cloned()
            .collect();
        physical.sort();
        let mut disks: Vec<_> = r.disk.keys().cloned().collect();
        disks.sort();
        let mut rx_total = 0.;
        let mut tx_total = 0.;
        for d in &physical {
            rx_total += r.net[d].0 as f64;
            tx_total += r.net[d].1 as f64;
        }
        let freq: Vec<_> = read("/proc/cpuinfo")
            .lines()
            .filter_map(|l| {
                l.strip_prefix("cpu MHz")?
                    .split_once(':')?
                    .1
                    .trim()
                    .parse::<f64>()
                    .ok()
            })
            .collect();
        let clock = if freq.is_empty() {
            String::new()
        } else {
            format!(
                "{:.2} GHz",
                freq.iter().sum::<f64>() / freq.len() as f64 / 1000.
            )
        };
        let charts = [
            [usage("cpu"), None],
            [used, sw],
            [rd, wr],
            [rx, tx],
            [sensors.load, sensors.vram],
        ];
        let titles = [
            self.model.clone(),
            format!("{} usable RAM   ·   {} swap", size(ram), size(swap)),
            format!(
                "{}   {}",
                disks.join(", "),
                if disks.len() == 1 { &sensors.drive } else { "" }
            ),
            physical.join(", "),
            if sensors.gpu.is_empty() {
                "No active utilization source · See Hardware".into()
            } else {
                sensors.gpu.clone()
            },
        ];
        let stats = [
            [
                clock,
                cores.len().to_string(),
                tasks.len().to_string(),
                sensors
                    .cpu
                    .map(|v| format!("{v:.1} °C"))
                    .unwrap_or_default(),
            ],
            [
                size(ram),
                size(field("MemAvailable:")),
                size(field("Cached:")),
                size(swap),
            ],
            [
                sensors.root.clone(),
                sensors.free.clone(),
                if disks.len() == 1 {
                    sensors.disk_temp.clone()
                } else {
                    String::new()
                },
                disks.len().to_string(),
            ],
            [
                if physical.is_empty() {
                    String::new()
                } else {
                    size(Some(rx_total))
                },
                if physical.is_empty() {
                    String::new()
                } else {
                    size(Some(tx_total))
                },
                physical.len().to_string(),
                (r.net.len() - physical.len()).to_string(),
            ],
            [
                sensors
                    .temperature
                    .map(|v| format!("{v:.1} °C"))
                    .unwrap_or_default(),
                sensors.watts.clone(),
                size(sensors.capacity),
                size(sensors.capacity.zip(sensors.vram).map(|(t, u)| t - u)),
            ],
        ];
        self.prev = r;
        self.time = Some(at);
        Frame {
            at,
            wall,
            values,
            charts,
            cores,
            titles,
            stats,
            limits: [ram, swap, sensors.capacity],
            devices,

            tasks,
            gap,
            fresh_sensors,
            probes: if fresh_sensors {
                sensors.probes
            } else {
                vec![]
            },
            temperatures: [sensors.cpu, sensors.temperature],
            psi: ["memory", "cpu", "io"]
                .map(|k| crate::guard::pressure(&read(format!("/proc/pressure/{k}")))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_is_missing() {
        assert_eq!(delta((3, 2), (4, 1)), None);
        assert_eq!(delta((4, 2), (4, 2)), Some((0, 0)));
        assert_ne!(pct(None), pct(Some(0.)))
    }
    #[test]
    fn exclude_guest_time() {
        assert_eq!(cpu("cpu 20 0 10 50 10 5 3 2 10 0"), Some((40, 100)))
    }
    #[test]
    fn process_name_and_identity() {
        let (start, t) = parse_task(
            "10 (engine ) test) S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21",
        )
        .unwrap();
        assert_eq!((start, t.ticks, t.rss), (19, 23, 21));
        assert_eq!(t.name, "engine ) test");
    }
    #[test]
    fn disk_rates() {
        let a = Counters::from([("test".into(), (12, 4))]);
        let b = Counters::from([("test".into(), (10, 0))]);
        assert_eq!(
            traffic(&a, &b, 2., false, &mut String::new()),
            (Some(512.), Some(1024.))
        )
    }
    #[test]
    fn missing_io() {
        assert_eq!(io(""), None);
        assert_eq!(io("read_bytes: 123\nwrite_bytes: 0"), Some((123, 0)))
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
