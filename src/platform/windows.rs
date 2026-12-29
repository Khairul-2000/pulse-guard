//! Read-only Windows snapshot adapter. No administrator rights required.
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
pub struct Sampler(CpuTicks);
impl Sampler {
    pub fn new() -> Self {
        Self(CpuTicks::default())
    }
}
impl Collector for Sampler {
    fn sample(&mut self, _: Mode) -> Frame {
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
        frame.devices = "Windows snapshot preview · CPU and physical memory only".into();
        frame
    }
}
