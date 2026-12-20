//! Updates from the signed GitHub releases.
//!
//! The work has two parts with different rights:
//!
//! 1. The service (user `gatefold`) finds the latest release, downloads
//!    `gatefold-aarch64`, `BUILD.json`, `SHA256SUMS` and `SHA256SUMS.sig`,
//!    and checks them. Then it writes `update/request.json` in the data
//!    directory. It cannot change `/usr/local/bin`.
//! 2. `gatefold-update.path` sees the request and starts
//!    `gatefold-update.service` (root). This runs `gatefold update apply`
//!    from the installed binary. The helper copies the staged files to a
//!    folder that only root can write, and checks them again with the
//!    public key in the installed binary. It keeps the current binary and a
//!    copy of the settings, installs the new binary and restarts the
//!    service. If the new service is not healthy, it puts back the previous
//!    binary and settings.
//!
//! The request has no content that the helper trusts. The helper installs
//! only a binary that the release key signed, and only a newer version.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::store::write_atomic;

pub const REPO: &str = "Odd-Orbit-Software/Gatefold";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const BINARY: &str = "gatefold-aarch64";
pub const PLATFORM: &str = "aarch64-unknown-linux-gnu";
/// The path unit that `install-pi.sh` installs. Without it, a request
/// starts nothing.
pub const PATH_UNIT: &str = "/etc/systemd/system/gatefold-update.path";
const PUBLIC_KEY_PEM: &str = include_str!("../../../deploy/release-key.pub");
/// The SPKI header of an Ed25519 public key (RFC 8410), before the 32 key bytes.
const ED25519_SPKI: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];
const MAX_BINARY: u64 = 64 * 1024 * 1024;
const MAX_SMALL: u64 = 64 * 1024;
const MAX_NOTES: usize = 16 * 1024;
const FILES: [&str; 4] = ["SHA256SUMS", "SHA256SUMS.sig", "BUILD.json", BINARY];
/// The data files that the helper copies before an update, and puts back
/// after a rollback. Photos stay in place: a new version does not change
/// them.
const STATE_FILES: [&str; 8] = [
    "config.json",
    "accounts.json",
    "auth.json",
    "sessions.json",
    "tokens.json",
    "secrets.bin",
    "key.bin",
    "last-number",
];

// ------------------------------------------------------------- versions

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u64, pub u64, pub u64);

impl Version {
    /// `1.2.3` or `v1.2.3`. No pre-release part: Gatefold releases have none.
    pub fn parse(s: &str) -> Option<Version> {
        let s = s.strip_prefix('v').unwrap_or(s);
        let mut parts = s.split('.');
        let mut next = || -> Option<u64> {
            let p = parts.next()?;
            if p.is_empty()
                || (p.len() > 1 && p.starts_with('0'))
                || !p.bytes().all(|b| b.is_ascii_digit())
            {
                return None;
            }
            p.parse().ok()
        };
        let v = Version(next()?, next()?, next()?);
        parts.next().is_none().then_some(v)
    }

    pub fn current() -> Version {
        Version::parse(CURRENT).expect("the crate version is a version")
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

// --------------------------------------------------------- verification

/// The 32 key bytes from a PEM public key.
pub fn parse_public_key(pem: &str) -> Result<[u8; 32]> {
    use base64::Engine;
    let body: String = pem
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .map(str::trim)
        .collect();
    let der = base64::engine::general_purpose::STANDARD
        .decode(body)
        .context("the public key is not base64")?;
    ensure!(
        der.len() == 44 && der[..12] == ED25519_SPKI,
        "the public key is not an Ed25519 key"
    );
    Ok(der[12..].try_into().expect("32 bytes"))
}

/// The release key in this binary.
pub fn release_key() -> [u8; 32] {
    parse_public_key(PUBLIC_KEY_PEM).expect("deploy/release-key.pub is an Ed25519 key")
}

pub fn signature_ok(key: &[u8; 32], message: &[u8], signature: &[u8]) -> bool {
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(message, signature)
        .is_ok()
}

/// `SHA256SUMS`: one `<hex>  <name>` line for each file.
pub fn parse_sums(text: &str) -> Result<HashMap<String, [u8; 32]>> {
    let mut sums = HashMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let (hex, name) = line
            .split_once("  ")
            .ok_or_else(|| anyhow!("SHA256SUMS has a line with no file name"))?;
        let name = name.trim_start_matches('*').trim();
        ensure!(hex.len() == 64, "SHA256SUMS has a hash that is not SHA-256");
        let mut hash = [0u8; 32];
        for (i, byte) in hash.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
                .context("SHA256SUMS has a hash that is not hex")?;
        }
        ensure!(
            sums.insert(name.to_string(), hash).is_none(),
            "SHA256SUMS names {name} two times"
        );
    }
    Ok(sums)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Build {
    pub version: String,
    pub tag: String,
    pub source_commit: String,
    pub platform: String,
}

fn sha256_file(path: &Path) -> Result<[u8; 32]> {
    let mut file = fs::File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().into())
}

fn read_small(path: &Path) -> Result<Vec<u8>> {
    let len = fs::metadata(path)
        .with_context(|| format!("reading {}", path.display()))?
        .len();
    ensure!(len <= MAX_SMALL, "{} is too large", path.display());
    Ok(fs::read(path)?)
}

/// Check a release folder: the signature of `SHA256SUMS`, the hash of the
/// binary and of `BUILD.json`, the platform, and a 64-bit ARM ELF binary.
pub fn verify_release(dir: &Path, key: &[u8; 32]) -> Result<Build> {
    let sums_text = read_small(&dir.join("SHA256SUMS"))?;
    let signature = read_small(&dir.join("SHA256SUMS.sig"))?;
    ensure!(
        signature_ok(key, &sums_text, &signature),
        "the signature of SHA256SUMS is not from the Gatefold release key"
    );
    let sums = parse_sums(std::str::from_utf8(&sums_text).context("SHA256SUMS is not text")?)?;
    for name in ["BUILD.json", BINARY] {
        let want = sums
            .get(name)
            .ok_or_else(|| anyhow!("SHA256SUMS has no hash for {name}"))?;
        ensure!(
            &sha256_file(&dir.join(name))? == want,
            "{name} does not match its SHA-256 hash"
        );
    }
    let build: Build = serde_json::from_slice(&read_small(&dir.join("BUILD.json"))?)
        .context("reading BUILD.json")?;
    let version =
        Version::parse(&build.version).ok_or_else(|| anyhow!("BUILD.json has no version"))?;
    ensure!(
        build.tag == format!("v{version}"),
        "BUILD.json names a different tag"
    );
    ensure!(
        build.platform == PLATFORM,
        "the release is for {}",
        build.platform
    );
    let binary = dir.join(BINARY);
    ensure!(
        fs::metadata(&binary)?.len() <= MAX_BINARY,
        "the binary is too large"
    );
    let mut head = [0u8; 20];
    fs::File::open(&binary)?.read_exact(&mut head)?;
    // ELF, 64-bit, little-endian, machine 0xb7 (AArch64).
    ensure!(
        head[..6] == [0x7f, b'E', b'L', b'F', 2, 1] && head[18..20] == [0xb7, 0],
        "the binary is not a 64-bit ARM Linux program"
    );
    Ok(build)
}

// ------------------------------------------------------------- releases

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Release {
    pub version: String,
    /// The release notes from the changelog, as Markdown.
    pub notes: String,
    pub url: String,
    /// RFC 3339.
    pub published: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

fn release_from(json: &[u8]) -> Result<Release> {
    let r: GithubRelease = serde_json::from_slice(json).context("reading the GitHub release")?;
    ensure!(
        !r.draft && !r.prerelease,
        "the latest release is not a stable release"
    );
    let version = Version::parse(&r.tag_name).ok_or_else(|| {
        anyhow!(
            "the latest release has the tag {}, not a version",
            r.tag_name
        )
    })?;
    let mut notes = r.body.unwrap_or_default();
    if notes.len() > MAX_NOTES {
        let mut end = MAX_NOTES;
        while !notes.is_char_boundary(end) {
            end -= 1;
        }
        notes.truncate(end);
        notes.push_str("\n\n…");
    }
    let expected = format!("https://github.com/{REPO}/releases/tag/");
    let url = if r.html_url.starts_with(&expected) {
        r.html_url
    } else {
        format!("{expected}v{version}")
    };
    Ok(Release {
        version: version.to_string(),
        notes,
        url,
        published: r.published_at.unwrap_or_default(),
    })
}

/// The latest stable release on GitHub.
pub async fn latest(client: &reqwest::Client) -> Result<Release> {
    let resp = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .send()
        .await
        .context("connecting to GitHub")?;
    let status = resp.status();
    if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::TOO_MANY_REQUESTS
    {
        bail!(RATE_LIMITED);
    }
    ensure!(status.is_success(), "GitHub answered {status}");
    let body = limited(resp, 512 * 1024).await?;
    release_from(&body)
}

async fn limited(mut resp: reqwest::Response, max: u64) -> Result<Vec<u8>> {
    if resp.content_length().is_some_and(|n| n > max) {
        bail!("the download is too large");
    }
    let mut out = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        out.extend_from_slice(&chunk);
        ensure!(out.len() as u64 <= max, "the download is too large");
    }
    Ok(out)
}

async fn download_file(client: &reqwest::Client, url: &str, path: &Path, max: u64) -> Result<()> {
    let mut resp = client
        .get(url)
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .with_context(|| format!("downloading {url}"))?;
    let status = resp.status();
    ensure!(status.is_success(), "GitHub answered {status} for {url}");
    if resp.content_length().is_some_and(|n| n > max) {
        bail!("{url} is too large");
    }
    let mut file = fs::File::create(path)?;
    let mut n = 0u64;
    while let Some(chunk) = resp.chunk().await? {
        n += chunk.len() as u64;
        ensure!(n <= max, "{url} is too large");
        file.write_all(&chunk)?;
    }
    file.sync_all()?;
    Ok(())
}

/// Folders and files in `<data>/update`.
pub struct Paths {
    pub dir: PathBuf,
}

impl Paths {
    pub fn new(data: &Path) -> Paths {
        Paths {
            dir: data.join("update"),
        }
    }
    fn download(&self) -> PathBuf {
        self.dir.join("download")
    }
    pub fn staged(&self) -> PathBuf {
        self.dir.join("staged")
    }
    pub fn request(&self) -> PathBuf {
        self.dir.join("request.json")
    }
    fn taken(&self) -> PathBuf {
        self.dir.join("request.taken")
    }
    pub fn outcome(&self) -> PathBuf {
        self.dir.join("status.json")
    }
    fn backup(&self) -> PathBuf {
        self.dir.join("backup")
    }
}

/// Download and check the files of a release, then put them in `staged`.
pub async fn stage(client: &reqwest::Client, data: &Path, version: Version) -> Result<Build> {
    let paths = Paths::new(data);
    fs::create_dir_all(&paths.dir)?;
    let download = paths.download();
    let _ = fs::remove_dir_all(&download);
    fs::create_dir(&download)?;
    let checked = async {
        for name in FILES {
            let url = format!("https://github.com/{REPO}/releases/download/v{version}/{name}");
            let max = if name == BINARY {
                MAX_BINARY
            } else {
                MAX_SMALL
            };
            download_file(client, &url, &download.join(name), max).await?;
        }
        let build = verify_release(&download, &release_key())?;
        ensure!(
            Version::parse(&build.version) == Some(version),
            "the release files are for version {}",
            build.version
        );
        Ok(build)
    }
    .await;
    // A release that fails a check does not stay on the SD card.
    let build = match checked {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_dir_all(&download);
            return Err(e);
        }
    };
    let staged = paths.staged();
    let _ = fs::remove_dir_all(&staged);
    fs::rename(&download, &staged)?;
    Ok(build)
}

#[derive(Serialize, Deserialize)]
struct Request {
    version: String,
    at: u64,
}

/// Ask the root helper to install the staged release.
pub fn request(data: &Path, version: Version) -> Result<()> {
    let body = serde_json::to_vec(&Request {
        version: version.to_string(),
        at: unix_now(),
    })?;
    write_atomic(&Paths::new(data).request(), &body)
}

// -------------------------------------------------------------- outcome

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The helper installed the new binary and waits for the service.
    Installing,
    /// The new version is healthy.
    Installed,
    /// The new version did not start. The previous version runs again.
    RolledBack,
    /// The helper did not install the release, or the rollback failed.
    Failed,
}

/// The result of the last update, in `update/status.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Outcome {
    pub phase: Phase,
    pub from: String,
    pub to: String,
    /// Unix seconds.
    pub at: u64,
    pub message: Option<String>,
}

pub fn read_outcome(data: &Path) -> Option<Outcome> {
    let bytes = read_small(&Paths::new(data).outcome()).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// -------------------------------------------------------------- service

const RATE_LIMITED: &str =
    "GitHub refused too many checks from this network. Try again in an hour.";

/// One sentence for the web UI. The log keeps the full chain.
pub fn owner_message(e: &anyhow::Error, during: Busy) -> String {
    let net = e.chain().any(|c| {
        c.downcast_ref::<reqwest::Error>()
            .is_some_and(|r| r.is_connect() || r.is_timeout() || r.is_request())
            || c.downcast_ref::<std::io::Error>().is_some_and(|io| {
                matches!(
                    io.kind(),
                    std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::ConnectionRefused
                        | std::io::ErrorKind::ConnectionReset
                )
            })
    });
    if net {
        return match during {
            Busy::Checking => {
                "Gatefold cannot connect to GitHub. Check the network of the frame, then try again."
                    .into()
            }
            _ => "The download stopped. Check the network of the frame, then try again.".into(),
        };
    }
    let top = e.to_string();
    match during {
        Busy::Checking => top,
        _ => format!("The release did not pass the checks: {top}. Gatefold installed nothing."),
    }
}

/// What the service does at this time.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Busy {
    Checking,
    Downloading,
    /// The release is staged. The helper restarts the service.
    Restarting,
}

#[derive(Clone, Debug, Default)]
struct CheckState {
    latest: Option<Release>,
    checked_at: Option<u64>,
    error: Option<String>,
    busy: Option<Busy>,
    /// Unix seconds: when the service asked the helper to install.
    requested_at: Option<u64>,
}

/// The update state for the web UI.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct View {
    pub current: &'static str,
    /// False on a computer, or on a Pi with no `gatefold-update.path`.
    pub supported: bool,
    /// A release newer than this version, if there is one.
    pub available: Option<Release>,
    pub latest: Option<String>,
    pub checked_at: Option<u64>,
    pub error: Option<String>,
    pub busy: Option<Busy>,
    /// The result of the last install.
    pub outcome: Option<Outcome>,
}

/// If the helper does not start in this time, the service stops waiting.
const HELPER_WAIT: u64 = 5 * 60;
pub const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Updater {
    data: PathBuf,
    supported: bool,
    client: Option<reqwest::Client>,
    state: std::sync::Mutex<CheckState>,
    changed: Box<dyn Fn() + Send + Sync>,
}

impl Updater {
    pub fn new(
        data: &Path,
        supported: bool,
        changed: impl Fn() + Send + Sync + 'static,
    ) -> Updater {
        Updater {
            data: data.to_path_buf(),
            supported,
            client: gatefold_providers::http_client().ok(),
            state: std::sync::Mutex::new(CheckState::default()),
            changed: Box::new(changed),
        }
    }

    /// True on a Pi that `install-pi.sh` set up for updates.
    pub fn system_supports_updates() -> bool {
        // A debug build can show the install flow on a computer. The
        // helper does not run there, so the install never ends.
        if cfg!(debug_assertions) && std::env::var_os("GATEFOLD_DEV_UPDATES").is_some() {
            return true;
        }
        cfg!(all(target_os = "linux", target_arch = "aarch64")) && Path::new(PATH_UNIT).exists()
    }

    pub fn supported(&self) -> bool {
        self.supported
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, CheckState> {
        self.state.lock().expect("update lock")
    }

    pub fn view(&self) -> View {
        let outcome = read_outcome(&self.data);
        let mut st = self.lock();
        if st.busy == Some(Busy::Restarting) {
            let asked = st.requested_at.unwrap_or(0);
            let failed = outcome
                .as_ref()
                .is_some_and(|o| o.at >= asked && o.phase == Phase::Failed);
            if failed {
                st.busy = None;
            } else if unix_now() > asked + HELPER_WAIT {
                st.busy = None;
                st.error = Some(
                    "The update did not start. Run install-pi.sh from the release one time, then try again."
                        .into(),
                );
            }
        }
        let current = Version::current();
        let available = st
            .latest
            .clone()
            .filter(|r| Version::parse(&r.version).is_some_and(|v| v > current));
        View {
            current: CURRENT,
            supported: self.supported,
            available,
            latest: st.latest.as_ref().map(|r| r.version.clone()),
            checked_at: st.checked_at,
            error: st.error.clone(),
            busy: st.busy,
            outcome,
        }
    }

    /// Ask GitHub for the latest release.
    pub async fn check(&self) {
        let Some(client) = self.client.clone() else {
            self.lock().error = Some("Gatefold cannot make HTTPS connections".into());
            return;
        };
        {
            let mut st = self.lock();
            if st.busy.is_some() {
                return;
            }
            st.busy = Some(Busy::Checking);
        }
        (self.changed)();
        let result = latest(&client).await;
        {
            let mut st = self.lock();
            st.busy = None;
            st.checked_at = Some(unix_now());
            match result {
                Ok(r) => {
                    st.latest = Some(r);
                    st.error = None;
                }
                Err(e) => {
                    tracing::warn!("update check: {e:#}");
                    st.error = Some(owner_message(&e, Busy::Checking));
                }
            }
        }
        (self.changed)();
    }

    /// Start to install `version`. The download continues after the
    /// response.
    pub fn install(self: &std::sync::Arc<Self>, version: &str) -> std::result::Result<(), String> {
        if !self.supported {
            return Err("Updates install only on a Pi that install-pi.sh set up".into());
        }
        let client = self
            .client
            .clone()
            .ok_or("Gatefold cannot make HTTPS connections")?;
        let target = Version::parse(version).ok_or("not a version")?;
        {
            let mut st = self.lock();
            if st.busy.is_some() {
                return Err("an update check or install is in progress".into());
            }
            let offered = st.latest.as_ref().and_then(|r| Version::parse(&r.version));
            if offered != Some(target) || target <= Version::current() {
                return Err(format!("version {version} is not the available update"));
            }
            st.busy = Some(Busy::Downloading);
            st.error = None;
        }
        (self.changed)();
        let me = self.clone();
        tokio::spawn(async move {
            let result = async {
                stage(&client, &me.data, target).await?;
                request(&me.data, target)
            }
            .await;
            {
                let mut st = me.lock();
                match result {
                    Ok(()) => {
                        tracing::info!(
                            "update {target} staged; the update helper restarts the service"
                        );
                        st.busy = Some(Busy::Restarting);
                        st.requested_at = Some(unix_now());
                    }
                    Err(e) => {
                        tracing::warn!("update {target}: {e:#}");
                        st.busy = None;
                        st.error = Some(owner_message(&e, Busy::Downloading));
                    }
                }
            }
            (me.changed)();
        });
        Ok(())
    }

    /// Check now and then once a day, until `stopping` is true.
    pub async fn run(self: std::sync::Arc<Self>, mut stopping: tokio::sync::watch::Receiver<bool>) {
        // Give the network and the panel time after a start.
        let mut wait = Duration::from_secs(90);
        loop {
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                _ = stopping.wait_for(|s| *s) => return,
            }
            self.check().await;
            wait = CHECK_EVERY;
        }
    }
}

// --------------------------------------------------------------- helper

/// What the root helper needs from the system. Tests replace it.
pub trait System {
    fn restart_service(&self) -> Result<()>;
    /// True when the service answers and stays up.
    fn healthy(&self) -> bool;
}

/// The real system: `systemctl` and a plain HTTP request to the service.
pub struct Systemd {
    pub health: String,
    pub wait: Duration,
}

impl System for Systemd {
    fn restart_service(&self) -> Result<()> {
        // gatefold.service allows few starts in 10 minutes. An update and a
        // rollback add two, so clear the count first.
        let _ = std::process::Command::new("systemctl")
            .args(["reset-failed", "gatefold.service"])
            .status();
        let status = std::process::Command::new("systemctl")
            .args(["restart", "gatefold.service"])
            .status()
            .context("running systemctl")?;
        ensure!(
            status.success(),
            "systemctl restart gatefold.service failed"
        );
        Ok(())
    }

    fn healthy(&self) -> bool {
        // The service must answer, then still answer 10 s later.
        let deadline = Instant::now() + self.wait;
        while Instant::now() < deadline {
            if http_ok(&self.health) {
                std::thread::sleep(Duration::from_secs(10));
                return http_ok(&self.health) && service_active();
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        false
    }
}

fn service_active() -> bool {
    std::process::Command::new("systemctl")
        .args(["is-active", "--quiet", "gatefold.service"])
        .status()
        .is_ok_and(|s| s.success())
}

/// A GET to `http://host:port/path` with no library: the helper has no
/// async runtime.
fn http_ok(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let Ok(mut stream) = std::net::TcpStream::connect(host) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let request = format!("GET /{path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut head = [0u8; 12];
    stream.read_exact(&mut head).is_ok()
        && (head.starts_with(b"HTTP/1.1 200") || head.starts_with(b"HTTP/1.0 200"))
}

/// Where the helper keeps its own files. Only root can write here.
pub struct Install {
    /// The installed binary, normally `/usr/local/bin/gatefold`.
    pub binary: PathBuf,
    /// Normally `/usr/local/lib/gatefold`.
    pub lib: PathBuf,
}

/// Run by `gatefold-update.service` as root.
pub fn apply(data: &Path, install: &Install, key: &[u8; 32], system: &dyn System) -> Result<()> {
    let paths = Paths::new(data);
    // Take the request first, so that the path unit does not start again.
    if fs::rename(paths.request(), paths.taken()).is_err() {
        return Ok(());
    }
    let _ = fs::remove_file(paths.taken());
    let owner = fs::metadata(data).context("reading the data directory")?;
    let from = CURRENT.to_string();
    let report = |phase: Phase, to: &str, message: Option<String>| -> Result<()> {
        let outcome = Outcome {
            phase,
            from: from.clone(),
            to: to.to_string(),
            at: unix_now(),
            message,
        };
        let path = paths.outcome();
        write_atomic(&path, &serde_json::to_vec_pretty(&outcome)?)?;
        chown_like(&path, &owner)
    };

    // Copy the staged files to a folder that the service cannot write, then
    // check the copies. Thus the files cannot change after the check.
    let incoming = install.lib.join("incoming");
    let _ = fs::remove_dir_all(&incoming);
    fs::create_dir_all(&incoming)?;
    let checked = (|| -> Result<Build> {
        for name in FILES {
            let from = paths.staged().join(name);
            let len = fs::metadata(&from)
                .with_context(|| format!("the staged release has no {name}"))?
                .len();
            ensure!(len <= MAX_BINARY, "{name} is too large");
            fs::copy(&from, incoming.join(name))?;
        }
        let build = verify_release(&incoming, key)?;
        let version = Version::parse(&build.version).expect("checked");
        ensure!(
            version > Version::current(),
            "version {version} is not newer than {CURRENT}"
        );
        Ok(build)
    })();
    let build = match checked {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_dir_all(&incoming);
            report(Phase::Failed, "", Some(format!("{e:#}")))?;
            return Err(e);
        }
    };
    let to = build.version.clone();
    // systemd puts these lines in the journal of gatefold-update.service.
    eprintln!("update: {} passed the signature and hash checks", build.tag);

    // Keep the current binary and the settings.
    let previous = install.lib.join("gatefold.previous");
    copy_atomic(&install.binary, &previous, 0o755)?;
    let backup = paths.backup();
    let _ = fs::remove_dir_all(&backup);
    fs::create_dir_all(&backup)?;
    chown_like(&backup, &owner)?;
    for name in STATE_FILES {
        let src = data.join(name);
        if src.exists() {
            let dst = backup.join(name);
            fs::copy(&src, &dst)?;
            chown_like(&dst, &owner)?;
        }
    }

    report(Phase::Installing, &to, None)?;
    copy_atomic(&incoming.join(BINARY), &install.binary, 0o755)?;
    let _ = fs::remove_dir_all(&incoming);
    eprintln!("update: installed {to} over {CURRENT}, restarting gatefold.service");
    let started = system.restart_service();
    if started.is_ok() && system.healthy() {
        let _ = fs::remove_dir_all(paths.staged());
        let _ = fs::remove_dir_all(&backup);
        report(Phase::Installed, &to, None)?;
        eprintln!("update: {to} is healthy");
        return Ok(());
    }
    let why = match started {
        Err(e) => format!("{e:#}"),
        Ok(()) => format!("version {to} did not start"),
    };

    // Roll back: the previous binary and the settings from before.
    eprintln!("update: {why}; putting back {CURRENT}");
    copy_atomic(&previous, &install.binary, 0o755)?;
    for name in STATE_FILES {
        let src = backup.join(name);
        let dst = data.join(name);
        if src.exists() {
            fs::copy(&src, &dst)?;
            chown_like(&dst, &owner)?;
        } else {
            let _ = fs::remove_file(&dst);
        }
    }
    let _ = fs::remove_dir_all(paths.staged());
    if system.restart_service().is_ok() && system.healthy() {
        report(Phase::RolledBack, &to, Some(why.clone()))?;
        bail!("{why}. Version {CURRENT} runs again");
    }
    report(
        Phase::Failed,
        &to,
        Some(format!("{why}, and version {CURRENT} did not start again")),
    )?;
    bail!("{why}, and the rollback did not start")
}

fn copy_atomic(from: &Path, to: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let tmp = to.with_extension("new");
    fs::copy(from, &tmp)
        .with_context(|| format!("copying {} to {}", from.display(), tmp.display()))?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
    fs::File::open(&tmp)?.sync_all()?;
    fs::rename(&tmp, to).with_context(|| format!("replacing {}", to.display()))?;
    Ok(())
}

/// Give a file the owner of the data directory, so that the service can
/// read it.
fn chown_like(path: &Path, owner: &fs::Metadata) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    match std::os::unix::fs::chown(path, Some(owner.uid()), Some(owner.gid())) {
        Ok(()) => Ok(()),
        // Tests run as a normal user and own the files already.
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Ok(()),
        Err(e) => Err(e).with_context(|| format!("changing the owner of {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::KeyPair;
    use std::cell::Cell;

    fn keypair() -> (ring::signature::Ed25519KeyPair, [u8; 32]) {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let pair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let public: [u8; 32] = pair.public_key().as_ref().try_into().unwrap();
        (pair, public)
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// A signed release folder, as `package-release.sh` makes it.
    fn release(dir: &Path, pair: &ring::signature::Ed25519KeyPair, version: &str) {
        fs::create_dir_all(dir).unwrap();
        let mut binary = vec![
            0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0xb7, 0,
        ];
        binary.extend_from_slice(version.as_bytes());
        fs::write(dir.join(BINARY), &binary).unwrap();
        let build = format!(
            "{{\"version\": \"{version}\", \"tag\": \"v{version}\", \"source_commit\": \"abc\", \"platform\": \"{PLATFORM}\"}}"
        );
        fs::write(dir.join("BUILD.json"), &build).unwrap();
        let sums = format!(
            "{}  gatefold-aarch64.tar.gz\n{}  {BINARY}\n{}  BUILD.json\n",
            hex(&[0; 32]),
            hex(&Sha256::digest(&binary)),
            hex(&Sha256::digest(build.as_bytes()))
        );
        fs::write(dir.join("SHA256SUMS"), &sums).unwrap();
        fs::write(
            dir.join("SHA256SUMS.sig"),
            pair.sign(sums.as_bytes()).as_ref(),
        )
        .unwrap();
    }

    #[test]
    fn the_owner_sees_one_sentence_for_a_network_error() {
        let io = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        let e = anyhow::Error::from(io).context("connecting to GitHub");
        let m = owner_message(&e, Busy::Checking);
        assert!(m.starts_with("Gatefold cannot connect to GitHub"), "{m}");
        assert!(!m.contains("os error"), "{m}");
        let e = anyhow!("SHA256SUMS has no hash for BUILD.json");
        let m = owner_message(&e, Busy::Downloading);
        assert!(m.ends_with("Gatefold installed nothing."), "{m}");
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(Version::parse("1.10.0") > Version::parse("1.9.9"));
        assert_eq!(Version::parse("v2.0.1"), Some(Version(2, 0, 1)));
        for bad in ["1.0", "1.0.0.0", "01.0.0", "1.0.0-rc.1", "", "v"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_release_key_in_the_binary_is_an_ed25519_key() {
        let key = release_key();
        assert_ne!(key, [0; 32]);
        assert!(
            parse_public_key("-----BEGIN PUBLIC KEY-----\nAAAA\n-----END PUBLIC KEY-----").is_err()
        );
    }

    #[test]
    fn a_signed_release_passes_and_any_change_fails() {
        let dir = tempfile::tempdir().unwrap();
        let (pair, key) = keypair();
        release(dir.path(), &pair, "1.2.0");
        let build = verify_release(dir.path(), &key).unwrap();
        assert_eq!(build.version, "1.2.0");

        // Another key.
        let (_, other) = keypair();
        assert!(verify_release(dir.path(), &other).is_err());

        // A changed binary.
        let mut bin = fs::read(dir.path().join(BINARY)).unwrap();
        bin.push(0);
        fs::write(dir.path().join(BINARY), &bin).unwrap();
        let e = verify_release(dir.path(), &key).unwrap_err().to_string();
        assert!(e.contains("does not match"), "{e}");

        // A changed SHA256SUMS that matches the changed binary.
        release(dir.path(), &pair, "1.2.0");
        let sums = fs::read_to_string(dir.path().join("SHA256SUMS")).unwrap();
        fs::write(
            dir.path().join("SHA256SUMS"),
            sums.replace("BUILD.json", "BUILD.jsonx"),
        )
        .unwrap();
        assert!(verify_release(dir.path(), &key).is_err());
    }

    #[test]
    fn a_release_for_another_platform_fails() {
        let dir = tempfile::tempdir().unwrap();
        let (pair, key) = keypair();
        release(dir.path(), &pair, "1.2.0");
        // Sign a BUILD.json for x86 with the right key.
        let build = br#"{"version": "1.2.0", "tag": "v1.2.0", "source_commit": "abc", "platform": "x86_64-unknown-linux-gnu"}"#;
        fs::write(dir.path().join("BUILD.json"), build).unwrap();
        let binary = fs::read(dir.path().join(BINARY)).unwrap();
        let sums = format!(
            "{}  {BINARY}\n{}  BUILD.json\n",
            hex(&Sha256::digest(&binary)),
            hex(&Sha256::digest(build))
        );
        fs::write(dir.path().join("SHA256SUMS"), &sums).unwrap();
        fs::write(
            dir.path().join("SHA256SUMS.sig"),
            pair.sign(sums.as_bytes()).as_ref(),
        )
        .unwrap();
        let e = verify_release(dir.path(), &key).unwrap_err().to_string();
        assert!(e.contains("x86_64"), "{e}");
    }

    #[test]
    fn the_github_answer_gives_the_release() {
        let json = br####"{"tag_name": "v1.1.0", "body": "### Added\n\n- Updates", "html_url": "https://github.com/Odd-Orbit-Software/Gatefold/releases/tag/v1.1.0", "published_at": "2026-12-20T10:00:00Z", "draft": false, "prerelease": false}"####;
        let r = release_from(json).unwrap();
        assert_eq!(r.version, "1.1.0");
        assert!(r.notes.contains("Updates"));
        // A link to another site becomes the release page.
        let json = br#"{"tag_name": "v1.1.0", "html_url": "https://evil.example/x"}"#;
        assert_eq!(
            release_from(json).unwrap().url,
            "https://github.com/Odd-Orbit-Software/Gatefold/releases/tag/v1.1.0"
        );
        assert!(release_from(br#"{"tag_name": "nightly", "html_url": ""}"#).is_err());
        assert!(
            release_from(br#"{"tag_name": "v2.0.0", "html_url": "", "prerelease": true}"#).is_err()
        );
    }

    struct Fake {
        healthy: Vec<bool>,
        calls: Cell<usize>,
        restarts: Cell<usize>,
    }

    impl System for Fake {
        fn restart_service(&self) -> Result<()> {
            self.restarts.set(self.restarts.get() + 1);
            Ok(())
        }
        fn healthy(&self) -> bool {
            let i = self.calls.get();
            self.calls.set(i + 1);
            self.healthy.get(i).copied().unwrap_or(false)
        }
    }

    fn setup(version: &str) -> (tempfile::TempDir, Install, [u8; 32]) {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("config.json"), b"old settings").unwrap();
        let (pair, key) = keypair();
        release(&Paths::new(&data).staged(), &pair, version);
        request(&data, Version::parse(version).unwrap()).unwrap();
        let bin = root.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("gatefold"), b"old binary").unwrap();
        let install = Install {
            binary: bin.join("gatefold"),
            lib: root.path().join("lib"),
        };
        (root, install, key)
    }

    fn newer() -> String {
        let v = Version::current();
        Version(v.0, v.1 + 1, 0).to_string()
    }

    #[test]
    fn a_healthy_update_installs_the_new_binary() {
        let (root, install, key) = setup(&newer());
        let data = root.path().join("data");
        let fake = Fake {
            healthy: vec![true],
            calls: Cell::new(0),
            restarts: Cell::new(0),
        };
        apply(&data, &install, &key, &fake).unwrap();
        assert!(
            fs::read(&install.binary)
                .unwrap()
                .ends_with(newer().as_bytes())
        );
        assert_eq!(
            fs::read(install.lib.join("gatefold.previous")).unwrap(),
            b"old binary"
        );
        let o = read_outcome(&data).unwrap();
        assert_eq!(
            (o.phase, o.to.as_str()),
            (Phase::Installed, newer().as_str())
        );
        assert!(!Paths::new(&data).request().exists());
        assert!(!Paths::new(&data).staged().exists());
        // A second start with no request does nothing.
        apply(&data, &install, &key, &fake).unwrap();
        assert_eq!(fake.restarts.get(), 1);
    }

    #[test]
    fn a_failed_start_puts_back_the_binary_and_the_settings() {
        let (root, install, key) = setup(&newer());
        let data = root.path().join("data");
        // The new version changes the settings, then does not start.
        struct Breaks<'a>(&'a Path, Fake);
        impl System for Breaks<'_> {
            fn restart_service(&self) -> Result<()> {
                if self.1.restarts.get() == 0 {
                    fs::write(self.0.join("config.json"), b"new settings").unwrap();
                    fs::write(self.0.join("tokens.json"), b"[]").unwrap();
                }
                self.1.restart_service()
            }
            fn healthy(&self) -> bool {
                self.1.healthy()
            }
        }
        let system = Breaks(
            &data,
            Fake {
                healthy: vec![false, true],
                calls: Cell::new(0),
                restarts: Cell::new(0),
            },
        );
        assert!(apply(&data, &install, &key, &system).is_err());
        assert_eq!(fs::read(&install.binary).unwrap(), b"old binary");
        assert_eq!(fs::read(data.join("config.json")).unwrap(), b"old settings");
        assert!(!data.join("tokens.json").exists());
        let o = read_outcome(&data).unwrap();
        assert_eq!(o.phase, Phase::RolledBack);
        assert!(o.message.unwrap().contains("did not start"));
    }

    #[test]
    fn the_helper_refuses_an_older_or_unsigned_release() {
        let (root, install, key) = setup(CURRENT);
        let data = root.path().join("data");
        let fake = Fake {
            healthy: vec![true],
            calls: Cell::new(0),
            restarts: Cell::new(0),
        };
        let e = apply(&data, &install, &key, &fake).unwrap_err().to_string();
        assert!(e.contains("not newer"), "{e}");
        assert_eq!(fs::read(&install.binary).unwrap(), b"old binary");
        assert_eq!(read_outcome(&data).unwrap().phase, Phase::Failed);
        assert_eq!(fake.restarts.get(), 0);

        let (root, install, _) = setup(&newer());
        let (_, other) = keypair();
        let data = root.path().join("data");
        assert!(apply(&data, &install, &other, &fake).is_err());
        assert_eq!(fs::read(&install.binary).unwrap(), b"old binary");
    }
}
