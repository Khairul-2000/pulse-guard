//! Read-only Windows monitoring. No administrator rights required.
mod counters;
mod processes;
pub mod tray;
use pulse_guard_core::engine::size;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
use pulse_guard_core::{engine::Frame, Collector, CpuTicks, Mode};

#[repr(C)]
#[derive(Default)]
struct FileTime {
    low: u32,
    high: u32,
}
impl FileTime {
    fn ticks(self) -> u64 {
        u64::from(self.high) << 32 | u64::from(self.low)
    }
}

#[repr(C)]
#[derive(Default)]
struct MemoryStatus {
    length: u32,
    load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_page_file: u64,
    avail_page_file: u64,
    total_virtual: u64,
    avail_virtual: u64,
    avail_extended_virtual: u64,
}
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
}
pub struct Sampler(CpuTicks, counters::Counters, processes::Processes);
impl Sampler {
    pub fn new() -> Self {
        Self(
            CpuTicks::default(),
            counters::Counters::new(),
            Default::default(),
        )
    }
}
impl Collector for Sampler {
    fn sample(&mut self, mode: Mode) -> Frame {
        let mut frame = Frame::empty();
        let (mut idle, mut kernel, mut user) = (
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
        );
        // GetSystemTimes includes idle ticks in kernel time.
        // https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
            if let Some(total) = kernel.ticks().checked_add(user.ticks()) {
                self.0.record(&mut frame, total, idle.ticks());
            }
        }
        let mut memory = MemoryStatus {
            length: std::mem::size_of::<MemoryStatus>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
            frame.set_memory(memory.total_phys, memory.avail_phys);
        }
        let cpus = std::thread::available_parallelism().map_or(1, usize::from);
        self.1.update(&mut frame);
        if mode == Mode::Foreground {
            frame.tasks = self.2.sample(frame.at, cpus);
            frame.titles[0] = format!("{cpus} logical processors");
            frame.titles[1] = "Physical memory".into();
            frame.titles[2] = "Physical disks · combined".into();
            frame.titles[3] = "Network interfaces · combined".into();
            frame.titles[4] = "Busiest GPU engine".into();
            frame.devices = format!(
                "Windows · {cpus} logical processors · {} RAM · {} processes",
                size(frame.limits[0]),
                frame.tasks.len()
            );
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_foreground_lists_processes() {
        let mut sampler = Sampler::new();
        assert!(sampler.sample(Mode::Background).tasks.is_empty());
        let frame = sampler.sample(Mode::Foreground);
        assert!(frame
            .tasks
            .iter()
            .any(|t| t.pid == std::process::id() && t.start != 0 && t.values[1].is_some()));
        assert!(frame.values[1].is_some());
    }
    #[test]
    fn sustained_cpu_pressure_warns_once() {
        let mut guard = pulse_guard_core::guard::Guard::default();
        let mut frame = Frame::empty();
        frame.set_memory(8 << 30, 4 << 30);
        frame.values[0] = Some(98.);
        assert!(guard.update(&frame, "").is_empty());
        frame.at += std::time::Duration::from_secs(11);
        let alerts = guard.update(&frame, "");
        assert_eq!(alerts.len(), 1);
        assert!(alerts[0].title.contains("CPU"));
        assert!(guard.update(&frame, "").is_empty());
    }
}
