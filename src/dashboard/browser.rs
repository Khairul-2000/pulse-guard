//! Single-user read-only server for the Windows and Mac previews.
//! Only two routes, both inside a random per-launch capability path.
#[cfg(not(target_os = "linux"))]
use super::sample;
use super::PAGE;
#[cfg(not(target_os = "linux"))]
use pulse_guard_core::{guard::Guard, Collector, Mode};
#[cfg(not(target_os = "linux"))]
use std::{
    io::{self, Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};
#[cfg(not(target_os = "linux"))]
fn token() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    #[cfg(target_os = "windows")]
    {
        #[link(name = "bcrypt")]
        extern "system" {
            fn BCryptGenRandom(
                provider: *mut std::ffi::c_void,
                buf: *mut u8,
                len: u32,
                flags: u32,
            ) -> i32;
        }
        if unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), 32, 2) } != 0 {
            return Err(io::Error::other("Session initialization failed"));
        }
    }
    #[cfg(not(target_os = "windows"))]
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.into_iter().map(|b| format!("{b:02x}")).collect())
}
fn route<'a>(
    request: &str,
    host: &str,
    path: &str,
    data: &'a str,
) -> Option<(&'static str, &'a str)> {
    let mut lines = request.lines();
    let mut first = lines.next()?.split_whitespace();
    if first.next()? != "GET" {
        return None;
    }
    let uri = first.next()?;
    if !lines.any(|l| {
        l.split_once(':')
            .is_some_and(|(key, v)| key.eq_ignore_ascii_case("host") && v.trim() == host)
    }) {
        return None;
    }
    match uri.strip_prefix(path)? {
        "" => Some(("text/html", PAGE)),
        "sample" => Some(("application/json", data)),
        _ => None,
    }
}
#[cfg(not(target_os = "linux"))]
pub fn run(mut sensor: impl Collector) -> io::Result<()> {
    #[cfg(target_os = "windows")]
    let Some(tray) =
        crate::platform::tray::Tray::start(std::env::args_os().any(|s| s == "--background"))?
    else {
        return Ok(());
    };
    let server = TcpListener::bind("127.0.0.1:0")?;
    let host = server.local_addr()?.to_string();
    let path = format!("/{}/", token()?);
    let url = format!("http://{host}{path}");
    server.set_nonblocking(true)?;
    #[cfg(target_os = "macos")]
    if std::process::Command::new("/usr/bin/open")
        .arg(&url)
        .spawn()
        .is_err()
    {
        eprintln!("Open {url} on this computer.")
    }
    let mut guard = Guard::default();
    let mut last = Instant::now();
    let mut next = last;
    let mut data = String::new();
    #[cfg(target_os = "windows")]
    let mut visible = false;
    loop {
        #[cfg(target_os = "macos")]
        if last.elapsed() >= Duration::from_secs(120) {
            break;
        }
        #[cfg(target_os = "windows")]
        if !tray.pump(&url) {
            break;
        }
        if Instant::now() >= next {
            #[cfg(target_os = "windows")]
            let mode = if visible && last.elapsed() < Duration::from_secs(6) {
                Mode::Foreground
            } else {
                Mode::Background
            };
            #[cfg(target_os = "macos")]
            let mode = Mode::Foreground;
            let frame = sensor.sample(mode);
            let alerts = guard.update(&frame, "");
            #[cfg(target_os = "windows")]
            for alert in alerts {
                tray.notify(&alert.title, &alert.body)
            }
            #[cfg(target_os = "macos")]
            drop(alerts);
            if mode == Mode::Foreground {
                data = sample(&frame, &guard, false);
            } else {
                data = String::new();
            }
            next =
                Instant::now() + Duration::from_secs(if mode == Mode::Foreground { 1 } else { 2 });
        }
        let mut stream = match server.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(60));
                continue;
            }
            Err(e) => return Err(e),
        };
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(1)))?;
        stream.set_write_timeout(Some(Duration::from_secs(1)))?;
        let mut buf = [0; 8192];
        let mut n = 0;
        let deadline = Instant::now() + Duration::from_secs(1);
        while n < buf.len() && Instant::now() < deadline {
            match stream.read(&mut buf[n..]) {
                Ok(0) | Err(_) => break,
                Ok(v) => n += v,
            }
            if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                break;
            }
        }
        if !buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
            continue;
        }
        let req = String::from_utf8_lossy(&buf[..n]);
        if let Some((ty, body)) = route(&req, &host, &path, &data) {
            #[cfg(target_os = "windows")]
            if data.is_empty() {
                if ty == "application/json" {
                    let _ = stream.write_all(
                        b"HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n",
                    );
                }
                visible = true;
                next = Instant::now();
                last = Instant::now();
                if ty == "application/json" {
                    continue;
                }
            }
            last = Instant::now();
            let _=write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: {ty}; charset=utf-8\r\nCache-Control: no-store\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len());
        } else {
            let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_and_capability_required() {
        let check = |s: &str| route(s, "127.0.0.1:123", "/secret/", "{}").is_some();
        assert!(check(
            "GET /secret/sample HTTP/1.1\r\nHost: 127.0.0.1:123\r\n"
        ));
        assert!(!check(
            "GET /secret/sample HTTP/1.1\r\nHost: example.com\r\n"
        ));
        assert!(!check("GET /sample HTTP/1.1\r\nHost: 127.0.0.1:123\r\n"));
        assert!(!check(
            "POST /secret/sample HTTP/1.1\r\nHost: 127.0.0.1:123\r\n"
        ));
    }
}
