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
fn fetch(url: &str, limit: &str) -> Result<Vec<u8>> {
    let out = Command::new("/usr/bin/curl")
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
            url,
        ])
        .output()
        .map_err(|_| "curl is unavailable.")?;
    if !out.status.success() {
        #[cfg(test)]
        eprintln!("{}", String::from_utf8_lossy(&out.stderr));
        return Err("GitHub unavailable. Check your connection or retry later.");
    }
    Ok(out.stdout)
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
fn latest() -> Result<Release> {
    parse(&fetch(
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=30"),
        "4194304",
    )?)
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
    Checked(Result<Release>, bool),
    Installed(Result<()>),
}
pub struct Updates {
    pub auto: bool,
    pub status: String,
    pub offer: Option<Release>,
    pub restart: bool,
    next: u64,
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
            notified: String::new(),
            rx: None,
            file: None,
        }
    }
}
impl Updates {
    pub fn load() -> Self {
        let mut s = Self {
            file: config(),
            ..Self::default()
        };
        if let Some(txt) = s.file.as_ref().and_then(|p| fs::read_to_string(p).ok()) {
            let mut lines = txt.lines();
            s.auto = lines.next() == Some("on");
            s.next = lines.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            s.notified = lines.next().unwrap_or_default().into();
            if s.next > now() + 86400 {
                s.next = 0
            }
            if s.auto && version(&s.notified) > version(VERSION) {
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
    pub fn check(&mut self, automatic: bool) {
        if self.busy() || self.restart {
            return;
        }
        self.status = "Checking GitHub…".into();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(Response::Checked(latest(), automatic));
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
            Err(_) => Response::Checked(Err("Update worker stopped."), false),
        };
        self.rx = None;
        match result {
            Response::Checked(res, automatic) => {
                self.next = now() + if res.is_ok() { 86400 } else { 3600 };
                match res {
                    Ok(r) if version(&r.name) > version(VERSION) => {
                        self.status = format!("Pulse Guard v{} is available.", r.name);
                        if (!automatic || self.auto)
                            && self.notified != r.name
                            && crate::guard::notify_action(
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
                        self.offer = None
                    }
                }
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
            Ok(Release {
                name: "1.2.3".into(),
                hash: "a".repeat(64),
            }),
            true,
        ))
        .unwrap();
        assert!(s.poll());
        assert_eq!(s.offer.as_ref().unwrap().name, "1.2.3");
        assert!(s.next >= now() + 86395);
        assert!(!s.restart);
        let (tx, rx) = mpsc::channel();
        s.rx = Some(rx);
        tx.send(Response::Checked(Err("Offline"), false)).unwrap();
        assert!(s.poll());
        assert!(s.offer.is_none());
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
        let r = latest().unwrap();
        println!("Checking {}", r.name);
        let dir = download(&r).unwrap();
        let mut bad = r.clone();
        bad.hash = "0".repeat(64);
        assert!(verify(&dir.0.join(r.file()), &bad).is_err());
    }
}
