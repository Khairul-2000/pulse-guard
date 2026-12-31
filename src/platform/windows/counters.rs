// Read localized performance counters through English paths. Each counter
// can fail independently on machines with missing providers or drivers.
use super::wide;
use pulse_guard_core::engine::{Frame, Value};
use std::{collections::HashMap, ptr};
type Handle = isize;
#[repr(C)]
struct Item {
    name: *const u16,
    status: u32,
    value: f64,
}
#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut Handle) -> u32;
    fn PdhAddEnglishCounterW(
        query: Handle,
        path: *const u16,
        user: usize,
        counter: *mut Handle,
    ) -> u32;
    fn PdhCollectQueryData(query: Handle) -> u32;
    fn PdhGetFormattedCounterArrayW(
        counter: Handle,
        format: u32,
        bytes: *mut u32,
        count: *mut u32,
        items: *mut Item,
    ) -> u32;
    fn PdhCloseQuery(query: Handle) -> u32;
}
pub struct Counters {
    query: Handle,
    counters: [Handle; 5],
    warm: bool,
}
impl Counters {
    pub fn new() -> Self {
        let mut s = Self {
            query: 0,
            counters: [0; 5],
            warm: false,
        };
        if unsafe { PdhOpenQueryW(ptr::null(), 0, &mut s.query) } != 0 {
            s.query = 0;
            return s;
        }
        for (slot, path) in s.counters.iter_mut().zip([
            r"\PhysicalDisk(*)\Disk Read Bytes/sec",
            r"\PhysicalDisk(*)\Disk Write Bytes/sec",
            r"\Network Interface(*)\Bytes Received/sec",
            r"\Network Interface(*)\Bytes Sent/sec",
            r"\GPU Engine(*)\Utilization Percentage",
        ]) {
            let mut h = 0;
            if unsafe { PdhAddEnglishCounterW(s.query, wide(path).as_ptr(), 0, &mut h) } == 0 {
                *slot = h
            }
        }
        s
    }
    pub fn update(&mut self, f: &mut Frame) {
        if self.query == 0 {
            return;
        }
        let ok = unsafe { PdhCollectQueryData(self.query) } == 0;
        let ready = std::mem::replace(&mut self.warm, ok);
        if !ok || !ready || f.gap {
            return;
        }
        for (i, h) in self.counters.iter().copied().enumerate() {
            if h == 0 {
                continue;
            }
            let result = read(h, i == 4);
            if i == 4 {
                f.charts[4][0] = result;
            } else {
                f.charts[2 + i / 2][i % 2] = result;
            }
        }
        for i in [2, 3] {
            f.values[i] = f.charts[i][0].zip(f.charts[i][1]).map(|(a, b)| a + b);
        }
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}
// Engine instances differ by process. Sum clients per engine, then show
// the busiest engine rather than adding simultaneous workloads together.
fn aggregate<'a>(rows: impl Iterator<Item = (&'a str, f64)>, gpu: bool) -> Value {
    let mut total = None;
    let mut engines = HashMap::new();
    for (name, x) in rows {
        if !x.is_finite() || x < 0. || name.eq_ignore_ascii_case("_Total") {
            continue;
        }
        if gpu {
            if let Some((_, id)) = name.split_once("_luid_") {
                *engines.entry(id).or_insert(0.) += x
            }
        } else {
            total = Some(total.unwrap_or(0.) + x)
        }
    }
    if gpu {
        engines.into_values().reduce(f64::max).map(|v| v.min(100.))
    } else {
        total
    }
}
fn read(h: Handle, gpu: bool) -> Value {
    let (mut n, mut count) = (0, 0);
    let query = |bytes: &mut u32, items: &mut u32, p| unsafe {
        PdhGetFormattedCounterArrayW(h, 0x200, bytes, items, p)
    };
    if query(&mut n, &mut count, ptr::null_mut()) != 0x800007d2 || n == 0 || n > 16 * 1024 * 1024 {
        return None;
    }
    // Both the item array and terminating UTF-16 names live in this buffer.
    let mut buf = vec![0u64; (n as usize).div_ceil(8)];
    let base = buf.as_mut_ptr();
    if query(&mut n, &mut count, base.cast()) != 0
        || count as usize > buf.len() * 8 / std::mem::size_of::<Item>()
    {
        return None;
    }
    let items = unsafe { std::slice::from_raw_parts(base.cast::<Item>(), count as usize) };
    let names = unsafe { std::slice::from_raw_parts(base.cast::<u16>(), buf.len() * 4) };
    let rows: Vec<_> = items
        .iter()
        .filter_map(|i| {
            if i.status > 1 {
                return None;
            }
            let off = (i.name as usize).checked_sub(base as usize)?;
            let tail = names.get(off / 2..)?;
            let len = tail.iter().position(|c| *c == 0)?;
            Some((String::from_utf16_lossy(&tail[..len]), i.value))
        })
        .collect();
    aggregate(rows.iter().map(|(s, v)| (s.as_str(), *v)), gpu)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_double_count() {
        assert_eq!(std::mem::size_of::<Item>(), 24);
        assert_eq!(
            aggregate([("0", 3.), ("1", 7.), ("_Total", 10.)].into_iter(), false),
            Some(10.)
        );
        assert_eq!(
            aggregate(
                [
                    ("pid_1_luid_a", 30.),
                    ("pid_2_luid_a", 45.),
                    ("pid_1_luid_b", 60.)
                ]
                .into_iter(),
                true
            ),
            Some(75.)
        );
        assert_eq!(aggregate([("bad", f64::NAN)].into_iter(), false), None);
    }
}
