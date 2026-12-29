use super::collector::read;
use pulse_guard_core::engine::Task;
use std::{fs, os::unix::fs::MetadataExt, process::Command};
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub id: String,
    pub pid: u32,
    pub start: u64,
    pub name: String,
    pub title: String,
    pub rss: f64,
}
pub fn list(tasks: &[Task]) -> Result<Vec<Window>, &'static str> {
    if std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland") {
        return Err("Window actions require X11. Use Processes to review memory on Wayland.");
    }
    let result = Command::new("/usr/bin/wmctrl")
        .arg("-lp")
        .output()
        .map_err(|_| "Install wmctrl to review open windows.")?;
    if !result.status.success() {
        return Err("No compatible window manager. Use Processes to review memory.");
    }
    let uid = fs::metadata("/proc/self")
        .map_err(|_| "Cannot verify desktop user.")?
        .uid();
    let mut windows = Vec::new();
    for line in String::from_utf8_lossy(&result.stdout).lines() {
        let mut f = line.split_whitespace();
        let Some(id) = f.next() else { continue };
        if !id.starts_with("0x") || u32::from_str_radix(&id[2..], 16).is_err() {
            continue;
        }
        if f.next() == Some("-1") {
            continue;
        }
        let Some(pid) = f.next().and_then(|p| p.parse::<u32>().ok()) else {
            continue;
        };
        if pid == std::process::id()
            || fs::metadata(format!("/proc/{pid}")).map(|m| m.uid()).ok() != Some(uid)
        {
            continue;
        }
        let Some(p) = tasks.iter().find(|p| p.pid == pid) else {
            continue;
        };
        let stat = read(format!("/proc/{pid}/stat"));
        if stat
            .rsplit_once(')')
            .and_then(|(_, s)| s.split_whitespace().nth(19)?.parse().ok())
            != Some(p.start)
        {
            continue;
        }
        f.next();
        let title = f.collect::<Vec<_>>().join(" ");
        if title.is_empty() {
            continue;
        }
        windows.push(Window {
            id: id.into(),
            pid,
            start: p.start,
            name: p.name.clone(),
            title,
            rss: p.values[1].unwrap_or(0.),
        });
    }
    windows.sort_by(|a, b| b.rss.total_cmp(&a.rss));
    Ok(windows)
}
impl Window {
    fn same(&self, other: &Window) -> bool {
        self.id == other.id
            && self.pid == other.pid
            && self.start == other.start
            && self.name == other.name
            && self.title == other.title
    }
    pub fn request_close(&self, tasks: &[Task]) -> Result<(), &'static str> {
        if !list(tasks)?.iter().any(|w| self.same(w)) {
            return Err("Window changed. Refresh and review again.");
        }
        let ok = Command::new("/usr/bin/wmctrl")
            .args(["-ic", &self.id])
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            Ok(())
        } else {
            Err("Window manager could not request a close.")
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recheck_identity() {
        let a = Window {
            id: "0x123".into(),
            pid: 12,
            start: 99,
            name: "test".into(),
            title: "old".into(),
            rss: 0.,
        };
        let mut b = a.clone();
        b.rss = 99.;
        assert!(a.same(&b));
        b.start += 1;
        assert!(!a.same(&b));
        b.start -= 1;
        b.title = "new".into();
        assert!(!a.same(&b));
    }
}
