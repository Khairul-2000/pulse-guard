//! Run against the actual binary on each host. Keep output out of CI logs,
//! since the Linux snapshot can include private hardware details.
use std::process::Command;
fn cli(arg: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pulse-guard"))
        .arg(arg)
        .output()
        .unwrap()
}
#[test]
fn reports_build_version() {
    let output = cli("--version");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains(env!("CARGO_PKG_VERSION")));
}
#[test]
fn snapshot_has_valid_percentages() {
    let out = cli("--snapshot");
    assert!(out.status.success(), "snapshot failed");
    let text = String::from_utf8(out.stdout).unwrap();
    let line = text.lines().next().unwrap();
    let fields: Vec<_> = line.split_whitespace().collect();
    assert_eq!((fields[0], fields[2]), ("CPU", "Memory"));
    for i in [1, 3] {
        let value = fields[i]
            .strip_suffix('%')
            .expect("expected percentage")
            .parse::<f64>()
            .unwrap();
        assert!((0.0..=100.).contains(&value));
    }
    #[cfg(target_os = "linux")]
    {
        assert!(text.contains("PROCESSOR"));
        assert!(text.contains("THERMAL LIMITS"));
        assert!(text.lines().last().unwrap().ends_with(" processes"));
    }
    #[cfg(target_os = "windows")]
    assert!(text.contains("logical processors") && text.contains("processes"));
    #[cfg(target_os = "macos")]
    {
        assert!(text.contains("snapshot preview"));
        assert_eq!((fields[5], fields[7]), ("—", "—"));
    }
}
#[cfg(target_os = "macos")]
#[test]
fn preview_rejects_background_mode() {
    assert!(!cli("--background").status.success());
}

#[cfg(target_os = "linux")]
#[test]
fn monitor_startup_does_not_link_webkit() {
    // Inspect the actual app, not the test harness. No display or bus needed.
    let out = Command::new("ldd")
        .arg(env!("CARGO_BIN_EXE_pulse-guard"))
        .output()
        .unwrap();
    assert!(out.status.success());
    let libs = String::from_utf8_lossy(&out.stdout);
    assert!(!libs.contains("libwebkitgtk"));
    assert!(!libs.contains("libjavascriptcoregtk"));
}
