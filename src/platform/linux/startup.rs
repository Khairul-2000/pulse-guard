// XDG desktop autostart is per user. Only manage entries we created.
use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
const MARK: &str = "X-PulseGuard-Managed=true";
fn path() -> io::Result<PathBuf> {
    let root = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".config"))
                .filter(|p| p.is_absolute())
        })
        .ok_or_else(|| io::Error::other("No configuration directory"))?;
    Ok(root.join("autostart/pulse-guard.desktop"))
}
fn entry(exe: &Path) -> io::Result<String> {
    let exe = exe
        .to_str()
        .filter(|p| !p.chars().any(char::is_control))
        .ok_or_else(|| io::Error::other("Unsupported executable path"))?;
    // Desktop Entry unescapes backslashes before parsing Exec quoting.
    let mut arg = String::new();
    for ch in exe.chars() {
        match ch {
            '%' => arg.push_str("%%"),
            '\\' | '"' | '$' | '`' => {
                arg.push_str("\\\\");
                if ch == '\\' {
                    arg.push_str("\\\\")
                } else {
                    arg.push(ch)
                }
            }
            _ => arg.push(ch),
        }
    }
    Ok(format!("[Desktop Entry]\nType=Application\nName=Pulse Guard\nExec=\"{arg}\" --background\nIcon=utilities-system-monitor\nTerminal=false\nX-GNOME-Autostart-enabled=true\n{MARK}\n"))
}
fn state(p: &Path) -> io::Result<bool> {
    match fs::read_to_string(p) {
        Ok(s) if s.lines().any(|l| l == MARK) => Ok(!s
            .lines()
            .any(|l| matches!(l, "Hidden=true" | "X-GNOME-Autostart-enabled=false"))),
        Ok(_) => Err(io::Error::other("Unmanaged startup file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
fn change(p: &Path, exe: &Path, on: bool) -> io::Result<()> {
    let active = state(p)?;
    if active == on {
        return Ok(());
    }
    if !on {
        return fs::remove_file(p);
    }
    let text = entry(exe)?;
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension(format!("tmp-{}", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let res = f
        .write_all(text.as_bytes())
        .and_then(|_| fs::rename(&tmp, p));
    if res.is_err() {
        let _ = fs::remove_file(tmp);
    }
    res
}
pub fn enabled() -> io::Result<bool> {
    state(&path()?)
}
pub fn toggle() -> io::Result<bool> {
    let p = path()?;
    let next = !state(&p)?;
    change(&p, &env::current_exe()?, next)?;
    Ok(next)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opt_in_and_remove() {
        let dir = env::temp_dir().join(format!("pulse-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("pulse.desktop");
        let exe = Path::new("/tmp/My App/100% pulse");
        assert!(!state(&file).unwrap());
        change(&file, exe, true).unwrap();
        assert!(state(&file).unwrap());
        assert!(fs::read_to_string(&file)
            .unwrap()
            .contains("Exec=\"/tmp/My App/100%% pulse\" --background"));
        change(&file, exe, false).unwrap();
        assert!(!file.exists());
        fs::write(&file, "unrelated").unwrap();
        assert!(change(&file, exe, true).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "unrelated");
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
