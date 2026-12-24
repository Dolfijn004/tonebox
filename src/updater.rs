//! Built-in GitHub Releases updater for Tonebox.
//!
//! Checks `GekkeTovie/tonebox` releases in the background, verifies the companion `.sha256`
//! checksum (pure Rust SHA-256), and launches `Tonebox-Setup-<version>.exe` so the official
//! Tonebox installer performs the in-place upgrade while preserving user settings.

use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_REPO: &str = "GekkeTovie/tonebox";

#[derive(Clone, Debug)]
pub struct ReleaseInfo {
    pub version: String,
    pub title: String,
    pub changelog: String,
    pub published_at: String,
    pub html_url: String,
    pub installer_name: Option<String>,
    pub installer_url: Option<String>,
    pub installer_size: u64,
    pub sha256_url: Option<String>,
}

#[derive(Clone, Debug)]
pub enum CheckOutcome {
    UpdateAvailable(ReleaseInfo),
    UpToDate { latest: String },
    Error(String),
}

#[derive(Clone, Debug)]
pub struct CheckResult {
    pub manual: bool,
    pub outcome: CheckOutcome,
}

#[derive(Clone, Debug)]
pub struct DownloadProgress {
    pub running: bool,
    pub finished: bool,
    pub succeeded: bool,
    pub cancelled: bool,
    pub phase: String,
    pub downloaded: u64,
    pub total: u64,
    pub file_path: Option<PathBuf>,
    pub error: Option<String>,
}

impl DownloadProgress {
    pub fn frac(&self) -> f32 {
        if self.total == 0 {
            if self.succeeded { 1.0 } else { 0.0 }
        } else {
            (self.downloaded as f32 / self.total as f32).clamp(0.0, 1.0)
        }
    }
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64, String)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let no_build = trimmed.split('+').next().unwrap_or(trimmed);
    let (core, pre) = match no_build.split_once('-') {
        Some((c, p)) => (c, p.to_lowercase()),
        None => (no_build, String::new()),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch, pre))
}

pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let (Some((a1, a2, a3, ap)), Some((b1, b2, b3, bp))) = (parse_semver(a), parse_semver(b)) else {
        return a.trim().cmp(b.trim());
    };
    match (a1, a2, a3).cmp(&(b1, b2, b3)) {
        Ordering::Equal => match (ap.is_empty(), bp.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => ap.cmp(&bp),
        },
        ord => ord,
    }
}

pub fn is_newer(current: &str, remote: &str) -> bool {
    compare_versions(remote, current) == Ordering::Greater
}

pub fn parse_sha256_file(text: &str) -> Option<String> {
    let token = text.split_whitespace().next()?.trim().to_ascii_lowercase();
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(token)
    } else {
        None
    }
}

/// The checksum the installer must match. A missing, unreadable or malformed `.sha256` stops the
/// update before the installer is downloaded or started.
fn checksum_from_response(status: u16, body: &str) -> Result<String, String> {
    if status != 200 {
        return Err(format!(
            "The update checksum file is missing (HTTP {status}), so Tonebox did not download or install the update. Try again later."
        ));
    }
    parse_sha256_file(body).ok_or_else(|| {
        "The update checksum file is not valid, so Tonebox did not download or install the update. Try again later.".to_string()
    })
}

/// Why a finished download is incomplete, or `None` when its size matches what was declared.
fn download_size_problem(written: u64, declared: Option<u64>) -> Option<String> {
    let want = declared.filter(|n| *n > 0)?;
    if written == want {
        None
    } else {
        Some(format!("Incomplete download ({written} of {want} bytes)."))
    }
}

pub fn spawn_check(ctx: egui::Context, manual: bool) -> Arc<Mutex<Option<CheckResult>>> {
    let slot = Arc::new(Mutex::new(None));
    let bg = Arc::clone(&slot);
    std::thread::Builder::new()
        .name("tonebox-update-check".into())
        .spawn(move || {
            let outcome = check_latest_blocking();
            if let Ok(mut g) = bg.lock() {
                *g = Some(CheckResult { manual, outcome });
            }
            ctx.request_repaint();
        })
        .ok();
    slot
}

/// A start asks GitHub at most this often, so opening Tonebox often never meets a limit.
pub const CHECK_EVERY_SECS: u64 = 6 * 60 * 60;

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Whether a start may ask GitHub, given when the last check finished.
pub fn due_for_a_check(last_unix: u64, now_unix: u64) -> bool {
    now_unix.saturating_sub(last_unix) >= CHECK_EVERY_SECS
}

/// Whether this start follows a Tonebox update that still has to re-apply Spicetify before
/// Spotify's engine starts. Starting Spotify during that apply loads a page Spicetify is
/// rewriting, which leaves the engine without Spicetify ("Spotify is still starting").
pub fn update_apply_pending(settings_file_exists: bool, last_version: &str, current: &str) -> bool {
    settings_file_exists && last_version != current
}

/// "12 minutes ago", for the line under the Check for updates button.
pub fn how_long_ago(secs: u64) -> String {
    let minutes = secs / 60;
    let plural = |n: u64, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    };
    if minutes < 1 {
        "just now".to_string()
    } else if minutes < 60 {
        format!("{} ago", plural(minutes, "minute", "minutes"))
    } else if minutes < 60 * 24 {
        format!("{} ago", plural(minutes / 60, "hour", "hours"))
    } else {
        format!("{} ago", plural(minutes / (60 * 24), "day", "days"))
    }
}

/// The tag in the address a `/releases/latest` redirect points at.
pub fn tag_from_location(location: &str) -> Option<String> {
    let last = location.trim().trim_end_matches('/').rsplit('/').next()?.trim();
    if last.is_empty() || !last.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(last.to_string())
}

fn user_agent() -> String {
    format!("Tonebox/{CURRENT_VERSION}")
}

/// The redirect itself is the answer, so this agent never follows one.
fn github_agent() -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .max_redirects(0)
            .http_status_as_error(false)
            .build(),
    )
}

/// The newest release tag, from the redirect of `github.com/<repo>/releases/latest`.
fn latest_tag(agent: &ureq::Agent) -> Result<(String, String), String> {
    let url = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    let resp = match agent.get(&url).header("User-Agent", &user_agent()).call() {
        Ok(r) => r,
        Err(e) => {
            logger("GET", &url, 0, &format!("failed: {e}"));
            return Err(format!("could not reach GitHub ({e})"));
        }
    };
    let status = resp.status().as_u16();
    let location = resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    logger("GET", &url, status, &location);
    if !(300..400).contains(&status) {
        return Err(format!("GitHub answered HTTP {status} instead of a redirect"));
    }
    let tag = tag_from_location(&location).ok_or_else(|| format!("no version in {location}"))?;
    Ok((tag, location))
}

/// The title, date and notes of one release, from its feed entry.
fn release_notes(agent: &ureq::Agent, tag: &str) -> Option<(String, String, String)> {
    let url = format!("https://github.com/{GITHUB_REPO}/releases.atom");
    let resp = agent.get(&url).header("User-Agent", &user_agent()).call().ok()?;
    let status = resp.status().as_u16();
    let body = resp.into_body().read_to_string().ok()?;
    logger("GET", &url, status, &format!("{} bytes", body.len()));
    if status != 200 {
        return None;
    }
    let mark = format!("/{tag}</id>");
    for entry in body.split("<entry>").skip(1) {
        let entry = entry.split("</entry>").next().unwrap_or(entry);
        if !entry.contains(&mark) {
            continue;
        }
        let title = tag_text(entry, "title").unwrap_or_else(|| format!("Tonebox {tag}"));
        let updated = tag_text(entry, "updated").unwrap_or_default();
        let published_at = updated.split('T').next().unwrap_or("").to_string();
        let notes = entry
            .find("<content")
            .and_then(|i| entry[i..].find('>').map(|j| i + j + 1))
            .and_then(|from| entry[from..].find("</content>").map(|len| &entry[from..from + len]))
            .map(html_to_text)
            .unwrap_or_default();
        return Some((title, published_at, notes));
    }
    None
}

fn tag_text(entry: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let from = entry.find(&open)? + open.len();
    let to = entry[from..].find(&close)? + from;
    Some(unescape_html(entry[from..to].trim()))
}

/// The release notes come as HTML from the feed; the window draws plain text.
pub fn html_to_text(html: &str) -> String {
    // The feed escapes its HTML (`&lt;h2&gt;`), so undo that first: only then are there tags to
    // strip.
    let mut marked = unescape_html(html);
    for (from, to) in [
        ("<br />", "\n"),
        ("<br/>", "\n"),
        ("<br>", "\n"),
        ("</p>", "\n"),
        ("</h1>", "\n"),
        ("</h2>", "\n"),
        ("</h3>", "\n"),
        ("</li>", "\n"),
        ("</ul>", "\n"),
        ("</ol>", "\n"),
        ("<li>", "\u{2022} "),
    ] {
        marked = marked.replace(from, to);
    }
    let mut plain = String::with_capacity(marked.len());
    let mut in_tag = false;
    for ch in marked.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => plain.push(c),
            _ => {}
        }
    }
    let plain = unescape_html(&plain);
    let mut lines: Vec<String> = Vec::new();
    for line in plain.lines() {
        let line = line.trim().to_string();
        if line.is_empty() && lines.last().is_none_or(|l: &String| l.is_empty()) {
            continue;
        }
        lines.push(line);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    // A list arrives with a newline of its own between the items, which would put a blank line
    // between every bullet.
    let mut out: Vec<String> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.is_empty()
            && out.last().is_some_and(|l| l.starts_with('\u{2022}'))
            && lines[i + 1..].iter().find(|l| !l.is_empty()).is_some_and(|l| l.starts_with('\u{2022}'))
        {
            continue;
        }
        out.push(line.clone());
    }
    out.join("\n")
}

fn unescape_html(text: &str) -> String {
    let mut out = text
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ");
    out = out.replace("&amp;", "&");
    out
}

fn logger(verb: &str, url: &str, status: u16, detail: &str) {
    if status == 0 {
        crate::logger::info(&format!("update check: {verb} {url} {detail}"));
    } else {
        crate::logger::info(&format!("update check: {verb} {url} -> {status} {detail}"));
    }
}

fn check_latest_blocking() -> CheckOutcome {
    // Two ordinary github.com pages, not the API. The API allows 60 requests per hour per address,
    // and a person who opens Tonebox often (or the launcher, which asks the same thing) reaches that
    // limit; then it answers 403 and nobody can update. The redirect of `/releases/latest` names the
    // newest tag, the feed carries its title and notes, and the file sits at the same address for
    // every release (`releases/download/<tag>/Tonebox-Setup-<version>.exe`, as build-installer.ps1
    // writes it). Only when the redirect fails is there nothing left to read.
    let agent = github_agent();
    let (tag, location) = match latest_tag(&agent) {
        Ok(v) => v,
        Err(reason) => {
            crate::logger::info(&format!("update check: stopped, {reason}"));
            return CheckOutcome::Error("Could not check for updates.".into());
        }
    };
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let meta = release_notes(&agent, &tag);
    let (title, published_at, changelog) = match meta {
        Some(v) => v,
        None => (format!("Tonebox {version}"), String::new(), String::new()),
    };
    let installer_name = format!("Tonebox-Setup-{version}.exe");
    let installer_url = format!("https://github.com/{GITHUB_REPO}/releases/download/{tag}/{installer_name}");
    let info = ReleaseInfo {
        version,
        title,
        changelog,
        published_at,
        html_url: location,
        installer_name: Some(installer_name),
        installer_url: Some(installer_url.clone()),
        installer_size: 0,
        sha256_url: Some(format!("{installer_url}.sha256")),
    };
    if is_newer(CURRENT_VERSION, &info.version) {
        CheckOutcome::UpdateAvailable(info)
    } else {
        CheckOutcome::UpToDate { latest: info.version }
    }
}

pub fn spawn_download_and_verify(
    ctx: egui::Context,
    release: ReleaseInfo,
) -> Arc<Mutex<DownloadProgress>> {
    let state = Arc::new(Mutex::new(DownloadProgress {
        running: true,
        finished: false,
        succeeded: false,
        cancelled: false,
        phase: "Connecting to GitHub…".into(),
        downloaded: 0,
        total: release.installer_size,
        file_path: None,
        error: None,
    }));
    let bg = Arc::clone(&state);
    std::thread::Builder::new()
        .name("tonebox-update-dl".into())
        .spawn(move || {
            let res = download_and_verify_blocking(&release, &bg, &ctx);
            if let Ok(mut g) = bg.lock() {
                g.running = false;
                g.finished = true;
                match res {
                    Ok(path) => {
                        g.succeeded = true;
                        g.phase = "Verified — Tonebox is updating…".into();
                        g.file_path = Some(path);
                    }
                    Err(e) => {
                        g.succeeded = false;
                        if !g.cancelled {
                            g.error = Some(e);
                        }
                    }
                }
            }
            ctx.request_repaint();
        })
        .ok();
    state
}

fn download_and_verify_blocking(
    release: &ReleaseInfo,
    state: &Arc<Mutex<DownloadProgress>>,
    ctx: &egui::Context,
) -> Result<PathBuf, String> {
    let url = release
        .installer_url
        .as_deref()
        .ok_or_else(|| "No Windows installer is attached to this release.".to_string())?;
    let raw_name = release
        .installer_name
        .as_deref()
        .unwrap_or("Tonebox-Setup.exe");
    let safe_name: String = raw_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();

    let dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("tonebox")
        .join("updates")
        .join(format!("v{}", release.version));
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create update folder: {e}"))?;
    let dest = dir.join(&safe_name);
    let part = dir.join(format!("{safe_name}.part"));

    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(12)))
            .timeout_recv_body(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build(),
    );

    let sha_url = release.sha256_url.as_deref().ok_or_else(|| {
        "This release has no checksum file, so Tonebox did not download or install the update. Try again later.".to_string()
    })?;
    let r = agent
        .get(sha_url)
        .header("User-Agent", &format!("Tonebox/{CURRENT_VERSION}"))
        .call()
        .map_err(|e| {
            format!("Could not download the update checksum ({e}), so Tonebox did not download or install the update. Try again later.")
        })?;
    let sha_status = r.status().as_u16();
    let sha_body = if sha_status == 200 {
        r.into_body().read_to_string().map_err(|e| {
            format!("Could not read the update checksum ({e}), so Tonebox did not download or install the update. Try again later.")
        })?
    } else {
        String::new()
    };
    let expected_sha = checksum_from_response(sha_status, &sha_body)?;

    let resp = agent
        .get(url)
        .header("User-Agent", &format!("Tonebox/{CURRENT_VERSION}"))
        .header("Accept", "application/octet-stream")
        .call()
        .map_err(|e| format!("Download failed: {e}"))?;

    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("Download failed with HTTP {status}."));
    }

    let mut declared_size = if release.installer_size > 0 { Some(release.installer_size) } else { None };
    if let Some(cl) = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
    {
        if cl > 0 {
            declared_size.get_or_insert(cl);
            if let Ok(mut g) = state.lock() {
                g.total = cl;
            }
        }
    }
    if let Ok(mut g) = state.lock() {
        g.phase = format!("Downloading {safe_name}…");
    }
    ctx.request_repaint();

    let mut reader = resp.into_body().into_reader();
    let mut file = File::create(&part).map_err(|e| format!("Could not create temp file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    let mut written = 0u64;

    loop {
        if state.lock().map(|g| g.cancelled).unwrap_or(false) {
            drop(file);
            let _ = fs::remove_file(&part);
            return Err("Update download cancelled.".into());
        }
        let n = reader.read(&mut buf).map_err(|e| {
            let _ = fs::remove_file(&part);
            format!("Network read error: {e}")
        })?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| {
            let _ = fs::remove_file(&part);
            format!("Disk write error: {e}")
        })?;
        hasher.update(&buf[..n]);
        written += n as u64;
        if let Ok(mut g) = state.lock() {
            g.downloaded = written;
        }
        ctx.request_repaint();
    }
    file.flush().ok();
    drop(file);

    if written == 0 {
        let _ = fs::remove_file(&part);
        return Err("Downloaded installer file was empty.".into());
    }
    if let Some(problem) = download_size_problem(written, declared_size) {
        let _ = fs::remove_file(&part);
        return Err(problem);
    }

    if let Ok(mut g) = state.lock() {
        g.phase = "Verifying SHA-256 checksum…".into();
    }
    ctx.request_repaint();
    let actual = hasher.finalize_hex();
    if actual != expected_sha {
        let _ = fs::remove_file(&part);
        return Err(format!(
            "SHA-256 mismatch! Expected {}, got {}.",
            &expected_sha[..12],
            &actual[..12]
        ));
    }

    let _ = fs::remove_file(&dest);
    fs::rename(&part, &dest).map_err(|e| format!("Could not finalize installer: {e}"))?;
    Ok(dest)
}

/// Arguments for the downloaded `Tonebox-Setup-<ver>.exe`: install without a window, then start the
/// installed Tonebox again. The old window is closed by the installer once the copy is ready.
pub const INSTALLER_ARGS: [&str; 2] = ["--silent", "--launch"];

/// Launches the downloaded `Tonebox-Setup-<ver>.exe` in the background so the update finishes and
/// Tonebox reopens by itself, without a window or terminal to click through.
pub fn launch_installer(installer_path: &Path) -> Result<(), String> {
    let mut cmd = Command::new(installer_path);
    cmd.args(INSTALLER_ARGS);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not start Tonebox Setup: {e}"))
}

pub fn open_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
}

// ---------------------------------------------------------------------------
// Minimal pure-Rust FIPS 180-4 SHA-256 (zero external crate overhead)
// ---------------------------------------------------------------------------

pub struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_len: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Sha256 {
    pub fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    pub fn finalize_hex(mut self) -> String {
        let bit_len = self.total_len * 8;
        self.update(&[0x80]);
        if self.buf_len > 56 {
            let pad = [0u8; 64];
            let rem = 64 - self.buf_len;
            self.update(&pad[..rem]);
        }
        let pad_zeros = 56 - self.buf_len;
        if pad_zeros > 0 {
            let pad = [0u8; 56];
            self.update(&pad[..pad_zeros]);
        }
        self.update(&bit_len.to_be_bytes());
        let mut out = String::with_capacity(64);
        for word in self.h {
            out.push_str(&format!("{word:08x}"));
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
        self.h[5] = self.h[5].wrapping_add(f);
        self.h[6] = self.h[6].wrapping_add(g);
        self.h[7] = self.h[7].wrapping_add(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_works() {
        assert_eq!(compare_versions("0.2.0", "0.1.38"), Ordering::Greater);
        assert!(is_newer("0.1.0", "v0.1.1"));
        assert!(is_newer("0.1.1", "0.2.0"));
        assert!(is_newer("0.1.0-beta.1", "0.1.0"));
        assert!(!is_newer("0.1.1", "v0.1.1"));
        assert!(!is_newer("0.2.0", "v0.1.9"));
    }

    #[test]
    fn the_tag_comes_out_of_the_redirect() {
        assert_eq!(
            tag_from_location("https://github.com/GekkeTovie/tonebox/releases/tag/v0.1.9"),
            Some("v0.1.9".to_string())
        );
        assert_eq!(
            tag_from_location("https://github.com/GekkeTovie/tonebox/releases/tag/v0.1.9/"),
            Some("v0.1.9".to_string())
        );
        assert_eq!(tag_from_location("https://github.com/GekkeTovie/tonebox/releases"), None);
    }

    #[test]
    fn the_update_installer_runs_silent_and_reopens_tonebox() {
        assert_eq!(INSTALLER_ARGS, ["--silent", "--launch"]);
    }

    #[test]
    fn a_start_waits_six_hours() {
        let start = 1_000_000;
        assert!(due_for_a_check(0, start));
        assert!(!due_for_a_check(start, start));
        assert!(!due_for_a_check(start, start + CHECK_EVERY_SECS - 1));
        assert!(due_for_a_check(start, start + CHECK_EVERY_SECS));
    }

    #[test]
    fn an_update_waits_for_spicetify_before_the_engine_starts() {
        // The update from 0.1.16 to 0.1.30 that got stuck: the settings file names the old version.
        assert!(update_apply_pending(true, "0.1.16", "0.1.30"));
        // An older settings file without a version is an update too.
        assert!(update_apply_pending(true, "", "0.1.30"));
        // A normal start, or a first start with no settings file yet, starts at once.
        assert!(!update_apply_pending(true, "0.1.30", "0.1.30"));
        assert!(!update_apply_pending(false, "", "0.1.30"));
    }

    #[test]
    fn the_doses_are_named_in_words() {
        assert_eq!(how_long_ago(10), "just now");
        assert_eq!(how_long_ago(60), "1 minute ago");
        assert_eq!(how_long_ago(90 * 60), "1 hour ago");
        assert_eq!(how_long_ago(3 * 60 * 60 + 5), "3 hours ago");
        assert_eq!(how_long_ago(2 * 24 * 60 * 60), "2 days ago");
    }

    #[test]
    fn the_feed_notes_become_plain_text() {
        // Exactly how the feed hands them over: the HTML is escaped.
        let feed = "&lt;h2&gt;Wat er nieuw is&lt;/h2&gt;\n&lt;p&gt;&lt;strong&gt;Korter&lt;/strong&gt;&lt;/p&gt;\n&lt;ul&gt;\n&lt;li&gt;Een &amp;amp; twee&lt;/li&gt;\n&lt;li&gt;Drie &amp;#39;x&amp;#39;&lt;/li&gt;\n&lt;/ul&gt;";
        assert_eq!(
            html_to_text(feed),
            "Wat er nieuw is\n\nKorter\n\n\u{2022} Een & twee\n\u{2022} Drie 'x'"
        );
    }

    #[test]
    fn sha256_matches_nist_vectors() {
        let hash = |msg: &[u8]| {
            let mut s = Sha256::new();
            s.update(msg);
            s.finalize_hex()
        };
        assert_eq!(hash(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hash(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            hash(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(hash(&[b'a'; 57]), "f13b2d724659eb3bf47f2dd6af1accc87b81f09f59f2b75e5c0bed6589dfe8c6");
        assert_eq!(hash(&[b'a'; 64]), "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb");
        assert_eq!(hash(&[b'a'; 100]), "2816597888e4a0d3a36b82b83316ab32680eb8f00f8cd3b904d681246d285a0e");
    }

    #[test]
    fn the_sha256_file_gives_a_lowercase_hash() {
        assert_eq!(
            parse_sha256_file("D13F91AC2D1CA187312810575F04FBE3110BE5DE283138131ACDB15C105CF5E6  Tonebox-Setup-0.1.0.exe\n").as_deref(),
            Some("d13f91ac2d1ca187312810575f04fbe3110be5de283138131acdb15c105cf5e6")
        );
    }

    #[test]
    fn a_missing_or_bad_checksum_stops_the_update() {
        let good = "D13F91AC2D1CA187312810575F04FBE3110BE5DE283138131ACDB15C105CF5E6  Tonebox-Setup-0.1.0.exe\n";
        assert!(checksum_from_response(200, good).is_ok());
        for (status, body) in [(404, ""), (500, good), (200, ""), (200, "not a checksum")] {
            let err = checksum_from_response(status, body).expect_err("must fail closed");
            assert!(err.contains("did not download or install"), "{err}");
        }
    }

    #[test]
    fn a_short_download_is_an_error() {
        assert_eq!(download_size_problem(100, Some(100)), None);
        assert_eq!(download_size_problem(100, None), None);
        assert_eq!(download_size_problem(100, Some(0)), None);
        assert!(download_size_problem(99, Some(100)).unwrap().contains("99 of 100"));
        assert!(download_size_problem(101, Some(100)).unwrap().contains("101 of 100"));
    }

    // The real download path against a local HTTP server: no GitHub, no installer started.

    #[derive(Clone)]
    struct Reply {
        status: u16,
        declared: Option<u64>,
        body: Vec<u8>,
    }

    fn ok(body: &[u8]) -> Reply {
        Reply { status: 200, declared: None, body: body.to_vec() }
    }

    fn not_found() -> Reply {
        Reply { status: 404, declared: Some(0), body: Vec::new() }
    }

    struct FakeServer {
        port: u16,
        hits: Arc<Mutex<Vec<String>>>,
        stop: Arc<std::sync::atomic::AtomicBool>,
        handle: Option<std::thread::JoinHandle<()>>,
    }

    impl FakeServer {
        fn start(sha: Reply, exe: Reply) -> FakeServer {
            use std::io::{Read as _, Write as _};
            use std::net::TcpListener;
            use std::sync::atomic::{AtomicBool, Ordering};
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            listener.set_nonblocking(true).unwrap();
            let hits = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let (h, s) = (Arc::clone(&hits), Arc::clone(&stop));
            let handle = std::thread::spawn(move || {
                while !s.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                            let mut raw = Vec::new();
                            let mut buf = [0u8; 4096];
                            while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
                                match stream.read(&mut buf) {
                                    Ok(0) | Err(_) => break,
                                    Ok(n) => raw.extend_from_slice(&buf[..n]),
                                }
                            }
                            let req = String::from_utf8_lossy(&raw);
                            let path = req.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("").to_string();
                            h.lock().unwrap().push(path.clone());
                            let reply = if path.ends_with(".sha256") { &sha } else { &exe };
                            let reason = if reply.status == 200 { "OK" } else { "Not Found" };
                            let head = format!(
                                "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                reply.status,
                                reason,
                                reply.declared.unwrap_or(reply.body.len() as u64)
                            );
                            let _ = stream.write_all(head.as_bytes());
                            let _ = stream.write_all(&reply.body);
                            let _ = stream.flush();
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            FakeServer { port, hits, stop, handle: Some(handle) }
        }

        fn url(&self, name: &str) -> String {
            format!("http://127.0.0.1:{}/{name}", self.port)
        }

        fn hits(&self) -> Vec<String> {
            self.hits.lock().unwrap().clone()
        }
    }

    impl Drop for FakeServer {
        fn drop(&mut self) {
            self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
            let _ = std::net::TcpStream::connect(("127.0.0.1", self.port));
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    fn local_release(server: &FakeServer, version: &str, installer_size: u64) -> ReleaseInfo {
        let file = format!("Tonebox-Setup-{version}.exe");
        ReleaseInfo {
            version: version.to_string(),
            title: format!("Tonebox {version}"),
            changelog: String::new(),
            published_at: String::new(),
            html_url: String::new(),
            installer_name: Some(file.clone()),
            installer_url: Some(server.url(&file)),
            installer_size,
            sha256_url: Some(server.url(&format!("{file}.sha256"))),
        }
    }

    fn fresh_state() -> Arc<Mutex<DownloadProgress>> {
        Arc::new(Mutex::new(DownloadProgress {
            running: true,
            finished: false,
            succeeded: false,
            cancelled: false,
            phase: String::new(),
            downloaded: 0,
            total: 0,
            file_path: None,
            error: None,
        }))
    }

    /// Runs the real download path and removes the cache folder it used afterwards.
    fn try_download(version: &str, server: &FakeServer, installer_size: u64) -> (Result<PathBuf, String>, PathBuf) {
        let dir = dirs::cache_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("tonebox")
            .join("updates")
            .join(format!("v{version}"));
        let _ = fs::remove_dir_all(&dir);
        let release = local_release(server, version, installer_size);
        let state = fresh_state();
        let ctx = egui::Context::default();
        let res = download_and_verify_blocking(&release, &state, &ctx);
        (res, dir)
    }

    #[test]
    fn a_download_stops_before_the_installer_without_a_good_checksum() {
        let file = "Tonebox-Setup-0.0.0-test-missing-sha.exe";
        let server = FakeServer::start(not_found(), ok(b"installer bytes"));
        let (res, dir) = try_download("0.0.0-test-missing-sha", &server, 0);
        let err = res.expect_err("a missing .sha256 must stop the download");
        assert!(err.contains("checksum file is missing") && err.contains("did not download or install"), "{err}");
        let hits = server.hits();
        assert_eq!(hits.len(), 1, "only the .sha256 URL is requested: {hits:?}");
        assert!(hits[0].ends_with(&format!("/{file}.sha256")), "{:?}", hits[0]);
        assert!(!dir.join(file).exists());
        let _ = fs::remove_dir_all(&dir);

        let file = "Tonebox-Setup-0.0.0-test-bad-sha.exe";
        let server = FakeServer::start(ok(b"not a checksum\n"), ok(b"installer bytes"));
        let (res, dir) = try_download("0.0.0-test-bad-sha", &server, 0);
        let err = res.expect_err("a malformed .sha256 must stop the download");
        assert!(err.contains("not valid") && err.contains("did not download or install"), "{err}");
        assert_eq!(server.hits().len(), 1, "the installer is not requested: {:?}", server.hits());
        assert!(!dir.join(file).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_short_or_truncated_download_leaves_no_installer_behind() {
        let payload = b"0123456789";
        let mut hash = Sha256::new();
        hash.update(payload);
        let sha_text = format!("{}  Tonebox-Setup-0.0.0-test.exe\n", hash.finalize_hex());

        // A full HTTP response that is shorter than the release's declared installer size.
        let server = FakeServer::start(ok(sha_text.as_bytes()), ok(payload));
        let (res, dir) = try_download("0.0.0-test-short-size", &server, 10_000);
        let err = res.expect_err("a size mismatch must stop the update");
        assert!(err.contains("Incomplete download (10 of 10000 bytes)"), "{err}");
        assert_eq!(server.hits().len(), 2);
        assert!(!dir.join("Tonebox-Setup-0.0.0-test-short-size.exe").exists());
        assert!(!dir.join("Tonebox-Setup-0.0.0-test-short-size.exe.part").exists());
        let _ = fs::remove_dir_all(&dir);

        // A connection that closes after 5 of the 1000 declared bytes.
        let trunc = Reply { status: 200, declared: Some(1000), body: b"short".to_vec() };
        let server = FakeServer::start(ok(sha_text.as_bytes()), trunc);
        let (res, dir) = try_download("0.0.0-test-truncated", &server, 0);
        let err = res.expect_err("a truncated body must stop the update");
        assert!(err.contains("Incomplete download") || err.contains("Network read error"), "{err}");
        assert!(!dir.join("Tonebox-Setup-0.0.0-test-truncated.exe").exists());
        assert!(!dir.join("Tonebox-Setup-0.0.0-test-truncated.exe.part").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_verified_download_succeeds_and_a_wrong_hash_does_not() {
        let payload = b"real installer bytes";
        let mut hash = Sha256::new();
        hash.update(payload);
        let good = format!("{}  Tonebox-Setup-0.0.0-test.exe\n", hash.finalize_hex());

        let server = FakeServer::start(ok(good.as_bytes()), ok(payload));
        let (res, dir) = try_download("0.0.0-test-good", &server, 0);
        let path = res.expect("matching size and hash must succeed");
        assert_eq!(fs::read(&path).unwrap(), payload);
        assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("Tonebox-Setup-0.0.0-test-good.exe"));
        let _ = fs::remove_dir_all(&dir);

        let other = format!("{}  Tonebox-Setup-0.0.0-test.exe\n", "0".repeat(64));
        let server = FakeServer::start(ok(other.as_bytes()), ok(payload));
        let (res, dir) = try_download("0.0.0-test-wrong-hash", &server, 0);
        let err = res.expect_err("a hash mismatch must stop the update");
        assert!(err.contains("SHA-256 mismatch"), "{err}");
        assert!(!dir.join("Tonebox-Setup-0.0.0-test-wrong-hash.exe").exists());
        assert!(!dir.join("Tonebox-Setup-0.0.0-test-wrong-hash.exe.part").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
