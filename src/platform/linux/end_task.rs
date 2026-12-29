use super::collector::read;
use pulse_guard_core::engine::Task;
use std::{
    fs,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::fs::MetadataExt,
    },
};
extern "C" {
    fn pidfd_open(pid: i32, flags: u32) -> i32;
    fn pidfd_send_signal(fd: i32, sig: i32, info: *const std::ffi::c_void, flags: u32) -> i32;
}
pub fn protected(p: &Task) -> bool {
    p.pid <= 1
        || p.pid == std::process::id()
        || matches!(
            p.name.as_str(),
            "systemd"
                | "dbus-daemon"
                | "dbus-broker"
                | "gnome-shell"
                | "gnome-session-b"
                | "gnome-session"
                | "Xwayland"
                | "Xorg"
                | "kwin_wayland"
                | "kwin_x11"
                | "plasmashell"
                | "xfce4-session"
                | "gdm-wayland-ses"
                | "pulse-guard"
                | "pulse-monitor"
                | "sway"
                | "weston"
        )
}
pub fn eligible(p: &Task) -> Result<(), &'static str> {
    if protected(p) {
        return Err("This process is protected.");
    }
    let root = format!("/proc/{}", p.pid);
    let uid = fs::metadata("/proc/self")
        .map_err(|_| "Cannot verify your account.")?
        .uid();
    let stat = read(format!("{root}/stat"));
    let (name, tail) = stat.rsplit_once(')').ok_or("Process has exited.")?;
    if tail.split_whitespace().nth(19).and_then(|v| v.parse().ok()) != Some(p.start)
        || name
            .split_once('(')
            .map(|(_, n)| n.replace(|c: char| c.is_control(), " "))
            .as_deref()
            != Some(&p.name)
        || matches!(tail.split_whitespace().next(), Some("Z" | "X"))
    {
        return Err("Process changed or exited. Select again.");
    }
    let status = read(format!("{root}/status"));
    let owners: Vec<_> = status
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))
        .unwrap_or("")
        .split_whitespace()
        .filter_map(|x| x.parse::<u32>().ok())
        .collect();
    if uid == 0 || owners != [uid; 4] {
        return Err("Only your own processes can be ended.");
    }
    Ok(())
}
pub fn terminate(p: &Task) -> Result<(), &'static str> {
    if protected(p) {
        return Err("This process is protected.");
    }
    // Pin the kernel process before rechecking its sampled identity. Never
    // fall back to kill(pid) if the descriptor cannot be obtained.
    let raw = unsafe { pidfd_open(p.pid.try_into().map_err(|_| "Invalid PID.")?, 0) };
    if raw < 0 {
        return Err("Cannot open process. It may have exited.");
    }
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    eligible(p)?;
    if unsafe { pidfd_send_signal(fd.as_raw_fd(), 15, std::ptr::null(), 0) } == 0 {
        Ok(())
    } else {
        Err("End request failed. Check permissions or refresh.")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_and_reused() {
        let mut task = Task {
            pid: std::process::id(),
            start: 0,
            name: "test".into(),
            values: [None; 3],
        };
        assert!(terminate(&task).is_err());
        task.pid = 1;
        assert!(protected(&task));
        task.pid = 123;
        task.name = "gnome-shell".into();
        assert!(protected(&task));
    }
    #[test]
    fn only_test_child() {
        use std::{os::unix::process::ExitStatusExt, process::Command};
        if fs::metadata("/proc/self").unwrap().uid() == 0 {
            return;
        }
        let mut child = Command::new("/usr/bin/sleep").arg("4").spawn().unwrap();
        let pid = child.id();
        let stat = read(format!("/proc/{pid}/stat"));
        let start = stat
            .split_whitespace()
            .nth(21)
            .unwrap()
            .parse::<u64>()
            .unwrap();
        let mut p = Task {
            pid,
            start: start + 1,
            name: "sleep".into(),
            values: [None; 3],
        };
        assert!(terminate(&p).is_err());
        assert!(child.try_wait().unwrap().is_none());
        p.start = start;
        terminate(&p).unwrap();
        assert_eq!(child.wait().unwrap().signal(), Some(15));
    }
}
