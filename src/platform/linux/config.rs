use pulse_guard_core::{guard::Guard, settings::Settings};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
pub static INTERVAL: AtomicU64 = AtomicU64::new(2500);
pub fn apply(guard: &mut Guard, settings: Settings) {
    INTERVAL.store(settings.interval, Ordering::Relaxed);
    guard.configure(settings)
}
fn path() -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|h| PathBuf::from(h).join(".config"))
                .filter(|p| p.is_absolute())
        })?;
    Some(dir.join("pulse-guard/settings-v1"))
}
pub fn load() -> Option<Settings> {
    match fs::read_to_string(path()?) {
        Ok(raw) => Settings::parse(&raw),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Settings::default()),
        _ => None,
    }
}
pub fn save(settings: &Settings) -> Result<(), String> {
    write(
        settings,
        &path().ok_or("No configuration directory available.")?,
    )
    .map_err(|e| format!("Could not save settings. {e}"))
}
fn write(settings: &Settings, path: &Path) -> std::io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = f
        .write_all(settings.encode().as_bytes())
        .and_then(|_| f.sync_all())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replace_settings() {
        let mut s = Settings::default();
        s.quiet = true;
        let dir = std::env::temp_dir().join(format!("pulse-settings-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("settings");
        write(&Settings::default(), &file).unwrap();
        write(&s, &file).unwrap();
        assert_eq!(
            Settings::parse(&fs::read_to_string(&file).unwrap()),
            Some(s.clone())
        );
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
