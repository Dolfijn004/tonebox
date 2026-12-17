//! Configuration, auth status and shared report types.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::logger;

use super::redact::RedactionOptions;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const DEFAULT_REPO: &str = "GekkeTovie/tonebox";

/// Optional build-time default relay endpoint (e.g. `TONEBOX_LOG_RELAY_URL=https://...`).
pub const BUILTIN_RELAY_URL: Option<&str> = option_env!("TONEBOX_LOG_RELAY_URL");
pub const BUILTIN_RELAY_KEY: Option<&str> = option_env!("TONEBOX_LOG_RELAY_KEY");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubmitMode {
    Auto,
    GitHubCli,
    GitHubToken,
    RelayWebhook,
    Browser,
}

impl SubmitMode {
    pub const ALL: [Self; 5] = [
        Self::Auto,
        Self::GitHubCli,
        Self::GitHubToken,
        Self::RelayWebhook,
        Self::Browser,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatic (best available)",
            Self::GitHubCli => "GitHub CLI (gh)",
            Self::GitHubToken => "GitHub Token (direct API)",
            Self::RelayWebhook => "Relay server (no GitHub login needed)",
            Self::Browser => "Open in browser (GitHub form)",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::GitHubCli => "GitHub CLI",
            Self::GitHubToken => "GitHub API",
            Self::RelayWebhook => "Relay",
            Self::Browser => "Browser",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ReporterConfig {
    pub repo: String,
    pub mode: SubmitMode,
    pub github_token: String,
    pub relay_url: String,
    pub relay_secret: String,
    pub labels_csv: String,
    pub include_ai_hints: bool,
    pub redaction: RedactionOptions,
    pub history: Vec<HistoryEntry>,
}

impl Default for ReporterConfig {
    fn default() -> Self {
        Self {
            repo: DEFAULT_REPO.into(),
            mode: SubmitMode::Auto,
            github_token: String::new(),
            relay_url: BUILTIN_RELAY_URL.unwrap_or("").into(),
            relay_secret: BUILTIN_RELAY_KEY.unwrap_or("").into(),
            labels_csv: "bug".into(),
            include_ai_hints: true,
            redaction: RedactionOptions::default(),
            history: Vec::new(),
        }
    }
}

impl ReporterConfig {
    pub fn parsed_labels(&self) -> Vec<String> {
        self.labels_csv
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

#[derive(Clone, Debug, Default)]
pub struct AuthStatus {
    pub gh_available: bool,
    pub gh_account: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp_utc: String,
    pub repo: String,
    pub title: String,
    pub method: String,
    pub issue_number: Option<u64>,
    pub issue_url: Option<String>,
    pub success: bool,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct SubmitOutcome {
    pub success: bool,
    pub method_used: SubmitMode,
    pub issue_number: Option<u64>,
    pub issue_url: Option<String>,
    pub message: String,
    pub copy_body_to_clipboard: Option<String>,
}

fn config_path() -> PathBuf {
    logger::log_dir().join("log-reporter.json")
}

pub fn load_config() -> ReporterConfig {
    let mut cfg: ReporterConfig = fs::read_to_string(config_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if cfg.relay_url.trim().is_empty() {
        if let Some(u) = BUILTIN_RELAY_URL {
            cfg.relay_url = u.to_string();
        }
    }
    if cfg.relay_secret.trim().is_empty() {
        if let Some(k) = BUILTIN_RELAY_KEY {
            cfg.relay_secret = k.to_string();
        }
    }
    cfg
}

pub fn save_config(cfg: &ReporterConfig) -> Result<(), String> {
    let dir = logger::log_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create config directory: {e}"))?;
    let json = serde_json::to_string_pretty(cfg).map_err(|e| format!("JSON error: {e}"))?;
    fs::write(config_path(), json).map_err(|e| format!("Cannot save reporter config: {e}"))
}

pub fn detect_gh_auth() -> AuthStatus {
    let out = silent_command("gh").args(["auth", "status"]).output();
    match out {
        Ok(o) if o.status.success() => {
            let combined = format!(
                "{}\n{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            let account = combined.lines().find_map(|line| {
                line.find("account ").and_then(|pos| {
                    line[pos + 8..]
                        .split_whitespace()
                        .next()
                        .map(|s| s.trim_matches(|c| c == '(' || c == ')').to_string())
                })
            });
            AuthStatus {
                gh_available: true,
                gh_account: account,
            }
        }
        _ => AuthStatus::default(),
    }
}

pub fn resolve_mode(cfg: &ReporterConfig, auth: &AuthStatus) -> SubmitMode {
    match cfg.mode {
        SubmitMode::Auto => {
            if !cfg.github_token.trim().is_empty() {
                SubmitMode::GitHubToken
            } else if !cfg.relay_url.trim().is_empty() {
                SubmitMode::RelayWebhook
            } else if auth.gh_available {
                SubmitMode::GitHubCli
            } else {
                SubmitMode::Browser
            }
        }
        other => other,
    }
}

pub(super) fn silent_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
