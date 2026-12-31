// Tool Help supplies names even when a protected process denies query access.
use super::FileTime;
use pulse_guard_core::engine::Task;
use std::{
    collections::HashMap,
    mem::{size_of, zeroed},
    time::Instant,
};

#[repr(C)]
struct Entry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    name: [u16; 260],
}
#[repr(C)]
#[derive(Default)]
struct Memory {
    size: u32,
    faults: u32,
    peak: usize,
    working: usize,
    other: [usize; 6],
}
#[link(name = "kernel32")]
extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
    fn Process32FirstW(snapshot: isize, entry: *mut Entry) -> i32;
    fn Process32NextW(snapshot: isize, entry: *mut Entry) -> i32;
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn CloseHandle(handle: isize) -> i32;
    fn K32GetProcessMemoryInfo(handle: isize, mem: *mut Memory, size: u32) -> i32;
    fn GetProcessTimes(
        handle: isize,
        start: *mut FileTime,
        end: *mut FileTime,
        kernel: *mut FileTime,
        user: *mut FileTime,
    ) -> i32;
    fn GetProcessIoCounters(handle: isize, values: *mut [u64; 6]) -> i32;
}
struct Handle(isize);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
#[derive(Default)]
pub struct Processes {
    previous: HashMap<(u32, u64), (u64, Option<u64>)>,
    last: Option<Instant>,
}
impl Processes {
    pub fn sample(&mut self, at: Instant, cpus: usize) -> Vec<Task> {
        let elapsed = self
            .last
            .replace(at)
            .map(|t| at.duration_since(t).as_secs_f64())
            .filter(|s| *s > 0. && *s <= 4.);
        let mut rows = Vec::new();
        let old = std::mem::take(&mut self.previous);
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(2, 0);
            if snapshot == -1 {
                return rows;
            }
            let snapshot = Handle(snapshot);
            let mut e: Entry = zeroed();
            e.size = size_of::<Entry>() as u32;
            let mut more = Process32FirstW(snapshot.0, &mut e);
            while more != 0 {
                let pid = e.pid;
                let len = e.name.iter().position(|&x| x == 0).unwrap_or(e.name.len());
                let name = String::from_utf16_lossy(&e.name[..len]);
                more = Process32NextW(snapshot.0, &mut e);
                if pid == 0 {
                    continue;
                }
                let mut task = Task {
                    pid,
                    start: 0,
                    name,
                    values: [None; 3],
                };
                let raw = OpenProcess(0x1000, 0, pid);
                if raw != 0 {
                    let h = Handle(raw);
                    let mut mem = Memory::default();
                    if K32GetProcessMemoryInfo(h.0, &mut mem, size_of::<Memory>() as u32) != 0 {
                        task.values[1] = Some(mem.working as f64);
                    }
                    let [mut start, mut end, mut kernel, mut user] = Default::default();
                    if GetProcessTimes(h.0, &mut start, &mut end, &mut kernel, &mut user) != 0 {
                        task.start = start.ticks();
                        let ticks = kernel.ticks().saturating_add(user.ticks());
                        let mut io = [0; 6];
                        let bytes = (GetProcessIoCounters(h.0, &mut io) != 0)
                            .then(|| io[3].saturating_add(io[4]));
                        let key = (pid, task.start);
                        if let (Some(dt), Some(&(t, b))) = (elapsed, old.get(&key)) {
                            task.values[0] = ticks
                                .checked_sub(t)
                                .map(|n| (n as f64 / (100000. * dt * cpus as f64)).min(100.));
                            task.values[2] = bytes
                                .zip(b)
                                .and_then(|(x, y)| x.checked_sub(y))
                                .map(|n| n as f64 / dt);
                        }
                        self.previous.insert(key, (ticks, bytes));
                    }
                }
                rows.push(task)
            }
        }
        rows
    }
}
