// Only contact the project's public release feed. Never execute URLs or
// commands supplied by release notes. Automatic checks cannot install.
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "Khairul-2000/pulse-guard";
type Result<T> = std::result::Result<T, &'static str>;
type Version = [u32; 3];
fn version(s: &str) -> Option<Version> {
    let v: Version = s
        .split('.')
        .map(|x| x.parse::<u32>().ok())
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    (format!("{}.{}.{}", v[0], v[1], v[2]) == s).then_some(v)
}
#[derive(Debug, Clone)]
pub struct Release {
    pub name: String,
    hash: String,
}
impl Release {
    fn file(&self) -> String {
        format!("pulse-guard_{}_amd64.deb", self.name)
    }
}
fn select(rows: &str) -> Result<Release> {
    rows.lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let name = parts.next()?.strip_prefix('v')?;
            let v = version(name)?;
            let file = parts.next()?;
            let hash = parts.next()?.strip_prefix("sha256:")?;
            if file != format!("pulse-guard_{name}_amd64.deb")
                || hash.len() != 64
                || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return None;
            }
            Some((
                v,
                Release {
                    name: name.into(),
                    hash: hash.to_ascii_lowercase(),
                },
            ))
        })
        .max_by_key(|(v, _)| *v)
        .map(|(_, r)| r)
        .ok_or("No compatible release with a SHA-256 digest was found.")
}
#[derive(Debug)]
struct Failure {
    message: &'static str,
    retry: u64,
}
fn failure(code: i32, meta: &str, t: u64) -> Failure {
    let mut fields = meta.split('|');
    let http = fields.next().unwrap_or("");
    let remaining = fields.next().unwrap_or("");
    let reset = fields
        .next()
        .and_then(|x| x.parse::<u64>().ok())
        .unwrap_or(0);
    let wait = fields
        .next()
        .and_then(|x| x.trim().parse::<u64>().ok())
        .unwrap_or(0);
    if http == "429" || http == "403" && (remaining == "0" || wait > 0) {
        let delay = reset.saturating_sub(t).max(wait);
        return Failure {
            message: "GitHub API rate limit reached.",
            retry: t + if delay == 0 {
                3600
            } else {
                delay.clamp(30, 86400) + 2
            },
        };
    }
    let message = match code {
        6 => "Cannot resolve GitHub’s address.",
        7 => "Connection to GitHub failed.",
        28 => "GitHub request timed out.",
        35 | 60 => "Secure connection to GitHub failed.",
        63 => "GitHub response exceeded the size limit.",
        22 if http == "403" => "GitHub denied access (403).",
        22 if http == "404" => "Release file unavailable (404).",
        _ => "GitHub request failed.",
    };
    Failure { message, retry: 0 }
}
fn request(url: &str, limit: &str) -> std::result::Result<Vec<u8>, Failure> {
    const TRAILER: &str = concat!(
        "\n%{http_code}|%header{x-ratelimit-remaining}|",
        "%header{x-ratelimit-reset}|%header{retry-after}"
    );
    let mut out = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "-fsSL",
            "--connect-timeout",
            "18",
            "--max-time",
            "45",
            "--max-filesize",
            limit,
            "--user-agent",
            "Pulse-Guard-Updater",
            "--write-out",
            TRAILER,
            url,
        ])
        .output()
        .map_err(|_| Failure {
            message: "curl is unavailable.",
            retry: 0,
        })?;
    let split = out
        .stdout
        .iter()
        .rposition(|b| *b == b'\n')
        .ok_or(Failure {
            message: "Missing HTTP status.",
            retry: 0,
        })?;
    let meta = String::from_utf8_lossy(&out.stdout[split + 1..]);
    if !out.status.success() || !meta.starts_with("200|") {
        return Err(failure(out.status.code().unwrap_or(-1), &meta, now()));
    }
    out.stdout.truncate(split);
    Ok(out.stdout)
}
fn fetch(url: &str, limit: &str) -> Result<Vec<u8>> {
    request(url, limit).map_err(|e| e.message)
}
// Read only canonical numeric tags. Download URLs always use our fixed repository.
fn atom_tag(feed: &str) -> Result<&str> {
    let prefix = format!(
        r#"<link rel="alternate" type="text/html" href="https://github.com/{REPO}/releases/tag/v"#
    );
    feed.lines()
        .filter_map(|l| l.trim().strip_prefix(&prefix)?.strip_suffix("\"/>"))
        .filter_map(|s| Some((version(s)?, s)))
        .max_by_key(|p| p.0)
        .map(|p| p.1)
        .ok_or("No compatible beta in the release feed.")
}
fn metadata(name: &str, hash: &str) -> Result<Release> {
    if version(name).is_none() || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid release details.");
    }
    Ok(Release {
        name: name.into(),
        hash: hash.to_ascii_lowercase(),
    })
}
fn manifest(name: &str, body: &str) -> Result<Release> {
    let (hash, file) = body
        .trim()
        .split_once("  ")
        .ok_or("Missing package checksum.")?;
    let release = metadata(name, hash)?;
    if file != release.file() {
        return Err("Unexpected checksum filename.");
    }
    Ok(release)
}
fn alternate() -> Result<Release> {
    let feed = fetch(
        &format!("https://github.com/{REPO}/releases.atom"),
        "4194304",
    )?;
    let text = String::from_utf8_lossy(&feed);
    let tag = atom_tag(&text)?;
    let sums = fetch(
        &format!("https://github.com/{REPO}/releases/download/v{tag}/SHA256SUMS"),
        "4096",
    )?;
    manifest(tag, &String::from_utf8_lossy(&sums))
}
struct Check {
    result: Result<Release>,
    retry: u64,
    note: &'static str,
}
fn latest(blocked: u64) -> Check {
    let error = if blocked > now() {
        Failure {
            message: "GitHub API rate limit reached.",
            retry: blocked,
        }
    } else {
        match request(
            &format!("https://api.github.com/repos/{REPO}/releases?per_page=30"),
            "4194304",
        ) {
            Ok(data) => {
                return Check {
                    result: parse(&data),
                    retry: 0,
                    note: "",
                }
            }
            Err(e) => e,
        }
    };
    Check {
        result: alternate(),
        retry: error.retry,
        note: error.message,
    }
}
fn parse(json: &[u8]) -> Result<Release> {
    const FILTER: &str = r#".[] | select(.draft == false) | .tag_name as $tag
        | .assets[] | select(.state == "uploaded") | [$tag,.name,.digest] | @tsv"#;
    let mut jq = Command::new("/usr/bin/jq")
        .args(["-r", FILTER])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "jq is unavailable.")?;
    let mut input = jq.stdin.take().unwrap();
    let bytes = json.to_vec();
    let writer = thread::spawn(move || input.write_all(&bytes));
    let out = jq
        .wait_with_output()
        .map_err(|_| "Cannot read GitHub response.")?;
    if !out.status.success() || !matches!(writer.join(), Ok(Ok(()))) {
        return Err("Invalid GitHub response.");
    }
    select(&String::from_utf8_lossy(&out.stdout))
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn verify(p: &Path, r: &Release) -> Result<()> {
    let out = Command::new("/usr/bin/sha256sum")
        .arg(p)
        .output()
        .map_err(|_| "Cannot compute checksum.")?;
    if !out.status.success()
        || String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            != Some(r.hash.as_str())
    {
        return Err("Checksum mismatch. Installation blocked.");
    }
    for (field, expected) in [
        ("Package", "pulse-guard"),
        ("Version", &r.name),
        ("Architecture", "amd64"),
    ] {
        let out = Command::new("/usr/bin/dpkg-deb")
            .arg("-f")
            .arg(p)
            .arg(field)
            .output()
            .map_err(|_| "Cannot inspect package.")?;
        if !out.status.success() || String::from_utf8_lossy(&out.stdout).trim() != expected {
            return Err("Unexpected package, version or architecture. Installation blocked.");
        }
    }
    Ok(())
}
fn download(r: &Release) -> Result<Temp> {
    let d = Command::new("/usr/bin/mktemp")
        .args(["-d", "/tmp/pulse-guard.XXXXXXXXXX"])
        .output()
        .map_err(|_| "Cannot create download folder.")?;
    if !d.status.success() {
        return Err("Cannot create download folder.");
    }
    let dir = Temp(PathBuf::from(String::from_utf8_lossy(&d.stdout).trim()));
    let p = dir.0.join(r.file());
    let bytes = fetch(
        &format!(
            "https://github.com/{REPO}/releases/download/v{}/{}",
            r.name,
            r.file()
        ),
        "33554432",
    )?;
    fs::write(&p, bytes).map_err(|_| "Download could not be saved.")?;
    verify(&p, r)?;
    Ok(dir)
}
fn install(r: &Release) -> Result<()> {
    if version(&r.name) <= version(VERSION) {
        return Err("Only newer releases can be installed.");
    }
    let dir = download(r)?;
    let status = Command::new("/usr/bin/pkexec")
        .args([
            "/usr/bin/apt-get",
            "--no-remove",
            "--no-install-recommends",
            "-y",
            "install",
        ])
        .arg(dir.0.join(r.file()))
        .stdin(Stdio::null())
        .status()
        .map_err(|_| "Ubuntu authorization is unavailable.")?;
    if !status.success() {
        return Err("Installation cancelled or failed. Check Ubuntu permissions and APT.");
    }
    let info = Command::new("/usr/bin/dpkg-query")
        .args(["-W", "-f=${Status} ${Version}", "pulse-guard"])
        .output()
        .map_err(|_| "Could not verify installed version.")?;
    if !info.status.success()
        || String::from_utf8_lossy(&info.stdout) != format!("install ok installed {}", r.name)
    {
        return Err("Could not verify installed version.");
    }
    Ok(())
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn config() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .filter(|p| p.is_absolute())
        .map(|p| p.join("pulse-guard/updates"))
}
enum Response {
    Checked(Check, bool),
    Installed(Result<()>),
}
pub struct Updates {
    pub auto: bool,
    pub status: String,
    pub offer: Option<Release>,
    pub restart: bool,
    next: u64,
    blocked: u64,
    notified: String,
    rx: Option<Receiver<Response>>,
    file: Option<PathBuf>,
}
impl Default for Updates {
    fn default() -> Self {
        Self {
            auto: false,
            status: "Check GitHub for newer releases, including public betas.".into(),
            offer: None,
            restart: false,
            next: 0,
            blocked: 0,
            notified: String::new(),
            rx: None,
            file: None,
        }
    }
}
impl Updates {
    pub fn load() -> Self {
        Self::from_path(config())
    }
    fn from_path(file: Option<PathBuf>) -> Self {
        let mut s = Self {
            file,
            ..Self::default()
        };
        if let Some(txt) = s.file.as_ref().and_then(|p| fs::read_to_string(p).ok()) {
            let mut lines = txt.lines();
            s.auto = lines.next() == Some("on");
            s.next = lines.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            s.notified = lines.next().unwrap_or_default().into();
            s.blocked = lines
                .next()
                .and_then(|v| v.parse().ok())
                .filter(|v| *v <= now() + 86402)
                .unwrap_or(0);
            if let Some((name, hash)) = lines.next().and_then(|l| l.split_once(' ')) {
                if let Ok(r) = metadata(name, hash) {
                    if version(name) > version(VERSION) {
                        s.status =
                            format!("Saved offer for v{name}. Check again for newer releases.");
                        s.offer = Some(r);
                    }
                }
            }
            if s.next > now() + 86402 {
                s.next = 0
            }
            if s.auto
                && s.offer.is_none()
                && s.blocked <= now()
                && version(&s.notified) > version(VERSION)
            {
                s.next = 0
            }
        }
        s
    }
    fn save(&self) -> std::io::Result<()> {
        let p = self
            .file
            .as_ref()
            .ok_or_else(|| std::io::Error::other("Settings unavailable"))?;
        fs::create_dir_all(p.parent().unwrap())?;
        let temp = p.with_extension(format!("tmp-{}", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        writeln!(
            file,
            "{}\n{}\n{}",
            if self.auto { "on" } else { "off" },
            self.next,
            self.notified
        )?;
        writeln!(file, "{}", self.blocked)?;
        if let Some(r) = &self.offer {
            writeln!(file, "{} {}", r.name, r.hash)?;
        }
        fs::rename(temp, p)
    }
    pub fn toggle(&mut self) {
        self.auto = !self.auto;
        self.next = 0;
        if self.save().is_err() {
            self.auto = !self.auto;
            self.status = "Could not save update settings.".into()
        }
    }
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
    pub fn display(&self) -> String {
        let left = self.blocked.saturating_sub(now());
        if left == 0 || self.busy() || self.restart {
            return self.status.clone();
        }
        let action = if self.auto {
            "Automatic API retry"
        } else {
            "API available"
        };
        format!(
            "{}  {action} in {}m {:02}s.",
            self.status,
            left / 60,
            left % 60
        )
    }
    pub fn check(&mut self, automatic: bool) {
        if self.busy() || self.restart {
            return;
        }
        let blocked = self.blocked;
        self.status = "Checking GitHub…".into();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(Response::Checked(latest(blocked), automatic));
        });
    }
    pub fn upgrade(&mut self) {
        if self.busy() || self.restart {
            return;
        }
        let Some(r) = self.offer.clone() else { return };
        self.status = format!(
            "Verifying v{} before requesting Ubuntu authorization…",
            r.name
        );
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(Response::Installed(install(&r)));
        });
    }
    pub fn poll(&mut self) -> bool {
        if self.auto && !self.busy() && !self.restart && now() >= self.next {
            self.check(true);
            return true;
        }
        let Some(rx) = &self.rx else { return false };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Response::Checked(
                Check {
                    result: Err("Update worker stopped."),
                    note: "",
                    retry: 0,
                },
                false,
            ),
        };
        self.rx = None;
        match result {
            Response::Checked(
                Check {
                    result: res,
                    retry,
                    note,
                },
                automatic,
            ) => {
                self.blocked = retry;
                self.next = if retry > now() {
                    retry
                } else {
                    now() + if res.is_ok() { 86400 } else { 3600 }
                };
                let fallback = if note.is_empty() {
                    String::new()
                } else if res.is_ok() {
                    format!("{note} Using release feed. ")
                } else {
                    format!("{note} Release feed failed. ")
                };

                match res {
                    Ok(r) if version(&r.name) > version(VERSION) => {
                        self.status = format!("Pulse Guard v{} is available.", r.name);
                        if (!automatic || self.auto)
                            && self.notified != r.name
                            && crate::platform::notifications::notify_action(
                                "Pulse Guard update available",
                                &format!(
                                    "Version {} is ready. Open Updates to review and install.",
                                    r.name
                                ),
                                4,
                            )
                            .is_ok()
                        {
                            self.notified = r.name.clone();
                        }
                        self.offer = Some(r);
                    }
                    Ok(r) => {
                        self.offer = None;
                        self.status =
                            format!("No newer package found. Latest on GitHub is v{}.", r.name);
                    }
                    Err(e) => {
                        self.status = e.into();
                        if let Some(r) = &self.offer {
                            self.status
                                .push_str(&format!(" Saved offer for v{}.", r.name));
                        }
                    }
                }
                self.status.insert_str(0, &fallback);
                if self.file.is_some() && self.save().is_err() {
                    self.status.push_str(" Preferences could not be saved.")
                }
            }
            Response::Installed(Ok(())) => {
                self.restart = true;
                self.status = "Installed. Restart Pulse Guard to use the new version.".into();
            }
            Response::Installed(Err(e)) => self.status = e.into(),
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_and_retry() {
        assert_eq!(failure(22, "403|0|1200|", 1000).retry, 1202);
        assert_eq!(failure(22, "403|9|1200|", 1000).retry, 0);
        assert_eq!(failure(22, "429|||90", 1000).retry, 1092);
        assert_eq!(failure(28, "000|||", 1000).retry, 0);
    }
    #[test]
    fn feed_and_checksum() {
        let line = |tag: &str| {
            format!(
                r#"<link rel="alternate" type="text/html" href="https://github.com/{REPO}/releases/tag/v{tag}"/>"#
            )
        };
        let feed = [line("1.2.0"), line("1.10.0"), line("9.0.0/../")].join("\n");
        assert_eq!(atom_tag(&feed).unwrap(), "1.10.0");
        assert!(atom_tag(&feed.replace(REPO, "other/project")).is_err());
        let text = format!("{}  pulse-guard_1.10.0_amd64.deb\n", "a".repeat(64));
        assert!(manifest("1.10.0", &text).is_ok());
        assert!(manifest("1.2.0", &text).is_err());
        assert!(manifest("1.10.0", &text.replace("aaaa", "xxxx")).is_err());
    }
    #[test]
    fn saved_offer_and_countdown() {
        let path = env::temp_dir().join(format!("pg-offer-{}", std::process::id()));
        let mut s = Updates::from_path(Some(path.clone()));
        let retry = now() + 120;
        let (tx, rx) = mpsc::channel();
        s.rx = Some(rx);
        tx.send(Response::Checked(
            Check {
                result: metadata("2.0.0", &"b".repeat(64)),
                retry,
                note: "Rate limited.",
            },
            true,
        ))
        .unwrap();
        assert!(s.poll());
        assert_eq!(s.next, retry);
        assert!(s.display().contains("release feed"));
        let s = Updates::from_path(Some(path.clone()));
        assert_eq!(s.blocked, retry);
        assert_eq!(s.offer.unwrap().name, "2.0.0");
        fs::remove_file(path).unwrap();
    }
    #[test]
    #[ignore = "downloads a real package using only the release feed"]
    fn public_fallback() {
        let r = latest(now() + 600).result.unwrap();
        println!("Fallback {}", r.name);
        download(&r).unwrap();
    }
    #[test]
    fn versions() {
        assert!(version("0.10.0") > version("0.9.9"));
        for bad in ["01.2.3", "1.2", "1.2.3-beta", "1.2.3/../"] {
            assert_eq!(version(bad), None)
        }
    }
    #[test]
    fn only_matching_assets() {
        let h = "a".repeat(64);
        let json = format!(
            r#"[{{"draft":false,"tag_name":"v0.10.0","prerelease":true,"assets":[{{"state":"uploaded","name":"pulse-guard_0.10.0_amd64.deb","digest":"sha256:{h}"}}]}},{{"draft":true,"tag_name":"v0.11.0","assets":[{{"state":"uploaded","name":"pulse-guard_0.11.0_amd64.deb","digest":"sha256:{h}"}}]}}]"#
        );
        assert_eq!(parse(json.as_bytes()).unwrap().name, "0.10.0");
        for invalid in ["arm64", "pulse-other", "sha256:123"] {
            let bad = json.replace("amd64", invalid);
            assert!(parse(bad.as_bytes()).is_err());
        }
        assert!(parse(json.replace(&h, "123").as_bytes()).is_err());
    }
    #[test]
    fn update_offer_and_retry() {
        let mut s = Updates::default();
        let (tx, rx) = mpsc::channel();
        s.rx = Some(rx);
        tx.send(Response::Checked(
            Check {
                retry: 0,
                note: "",
                result: Ok(Release {
                    name: "1.2.3".into(),
                    hash: "a".repeat(64),
                }),
            },
            true,
        ))
        .unwrap();
        assert!(s.poll());
        assert_eq!(s.offer.as_ref().unwrap().name, "1.2.3");
        assert!(s.next >= now() + 86395);
        assert!(!s.restart);
        let (tx, rx) = mpsc::channel();
        s.rx = Some(rx);
        tx.send(Response::Checked(
            Check {
                result: Err("Offline"),
                retry: 0,
                note: "",
            },
            false,
        ))
        .unwrap();
        assert!(s.poll());
        assert_eq!(s.offer.unwrap().name, "1.2.3");
        assert!(s.next <= now() + 3600);
    }
    #[test]
    fn disabled_by_default() {
        let mut s = Updates::default();
        assert!(!s.poll());
        assert!(!s.busy())
    }
    #[test]
    #[ignore = "contacts GitHub and verifies the public package without installing"]
    fn public_download() {
        let r = latest(0).result.unwrap();
        println!("Checking {}", r.name);
        let dir = download(&r).unwrap();
        let mut bad = r.clone();
        bad.hash = "0".repeat(64);
        assert!(verify(&dir.0.join(r.file()), &bad).is_err());
    }
}
