//! Read-only macOS snapshot adapter for Intel and Apple Silicon.
//! Mach layouts and flavor constants come from Apple's XNU headers:
//! https://github.com/apple-oss-distributions/xnu/tree/main/osfmk/mach
use pulse_guard_core::{engine::Frame, Collector, CpuTicks, Mode};
use std::ffi::{c_char, c_void};

const HOST_CPU_LOAD_INFO: i32 = 3;
const HOST_VM_INFO64: i32 = 4;
const CPU_STATE_IDLE: usize = 2;
#[link(name = "System")]
extern "C" {
    fn mach_host_self() -> u32;
    static mach_task_self_: u32;
    fn mach_port_deallocate(task: u32, port: u32) -> i32;
    fn host_statistics(host: u32, flavor: i32, info: *mut i32, count: *mut u32) -> i32;
    fn host_statistics64(host: u32, flavor: i32, info: *mut i32, count: *mut u32) -> i32;
    fn getpagesize() -> i32;
    fn sysctlbyname(
        name: *const c_char,
        old: *mut c_void,
        len: *mut usize,
        new: *mut c_void,
        newlen: usize,
    ) -> i32;
}
pub struct Sampler {
    host: u32,
    cpu: CpuTicks,
}
impl Sampler {
    pub fn new() -> Self {
        Self {
            host: unsafe { mach_host_self() },
            cpu: CpuTicks::default(),
        }
    }
}
impl Drop for Sampler {
    fn drop(&mut self) {
        if self.host != 0 {
            unsafe {
                mach_port_deallocate(mach_task_self_, self.host);
            }
        }
    }
}
// Mach returns the length in 32-bit words. Only the stable prefix of
// vm_statistics64 is used. The tail has room for later revisions.
#[repr(C, align(8))]
struct VmStats([u32; 128]);
fn memory(host: u32) -> Option<(u64, u64)> {
    let mut bytes = 0u64;
    let mut len = std::mem::size_of::<u64>();
    let mut vm = VmStats([0; 128]);
    let mut words = vm.0.len() as u32;
    // The caller provides writable output buffers and capacities for both APIs.
    unsafe {
        if sysctlbyname(
            b"hw.memsize\0".as_ptr().cast(),
            (&mut bytes as *mut u64).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        ) != 0
            || len != 8
        {
            return None;
        }
        if host_statistics64(host, HOST_VM_INFO64, vm.0.as_mut_ptr().cast(), &mut words) != 0
            || words < 3
        {
            return None;
        }
    }
    let page_size = u64::try_from(unsafe { getpagesize() })
        .ok()
        .filter(|n| *n > 0)?;
    // free_count includes speculative pages. Inactive pages are an estimate
    // of reclaimable memory, not an Activity Monitor pressure measurement.
    let available = (u64::from(vm.0[0]) + u64::from(vm.0[2])).checked_mul(page_size)?;
    Some((bytes, available))
}
impl Collector for Sampler {
    fn sample(&mut self, _: Mode) -> Frame {
        let mut frame = Frame::empty();
        let mut ticks = [0u32; 4];
        let mut count = ticks.len() as u32;
        if unsafe {
            host_statistics(
                self.host,
                HOST_CPU_LOAD_INFO,
                ticks.as_mut_ptr().cast(),
                &mut count,
            )
        } == 0
            && count == 4
        {
            self.cpu.record(
                &mut frame,
                ticks.into_iter().map(u64::from).sum(),
                u64::from(ticks[CPU_STATE_IDLE]),
            );
        }
        if let Some((total, available)) = memory(self.host) {
            frame.set_memory(total, available)
        }
        frame.devices="macOS snapshot preview · CPU and estimated memory use (total less free and inactive pages)".into();
        frame
    }
}
