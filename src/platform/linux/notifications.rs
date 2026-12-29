use pulse_guard_core::{engine::Frame, guard::Guard, Destination};
use std::process::Command;
pub fn evaluate(guard: &mut Guard, frame: &Frame, time: &str) {
    for alert in guard.update(frame, time) {
        let view = match alert.destination {
            Destination::Hardware => 2,
            Destination::Guard => 3,
            Destination::MemoryRelief => 5,
        };
        guard.alert_failed = send(&alert.title, &alert.body, view, alert.critical).is_err()
    }
}
pub static NOTIFICATION_VIEW: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);
pub fn notify(title: &str, body: &str) -> std::io::Result<()> {
    notify_action(title, body, 0)
}
pub fn notify_action(title: &str, body: &str, view: usize) -> std::io::Result<()> {
    send(title, body, view, false)
}
fn send(title: &str, body: &str, view: usize, critical: bool) -> std::io::Result<()> {
    let mut cmd = Command::new("/usr/bin/notify-send");
    if critical {
        cmd.args(["-u", "critical"]);
    }
    cmd.args([
        "-a",
        "Pulse Guard",
        "-i",
        "utilities-system-monitor",
        "-t",
        "10000",
    ]);
    if view != 0 {
        cmd.args([
            "-A",
            match view {
                2 => "open=View hardware",
                5 => "open=Memory relief",
                4 => "open=View update",
                _ => "open=Open Guard",
            },
        ]);
    }
    let child = cmd
        .args(["--", title, body])
        .stdout(std::process::Stdio::piped())
        .spawn()?;
    std::thread::spawn(move || {
        if let Ok(out) = child.wait_with_output() {
            if out.status.success() && out.stdout == b"open\n" {
                NOTIFICATION_VIEW.store(view, std::sync::atomic::Ordering::Relaxed)
            } else if !out.status.success() {
                eprintln!("Desktop notification could not be delivered")
            }
        }
    });
    Ok(())
}
