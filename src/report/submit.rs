//! Issue submission for the built-in log reporter.

use std::fs;
use std::io::Write;
#[cfg(not(target_os = "windows"))]
use std::process::Command;
use std::process::Stdio;

use serde_json::json;

use crate::logger;
use super::build::{BuiltIssue, build_browser_issue_url};
use super::config::{AuthStatus, HistoryEntry, ReporterConfig, SubmitMode, SubmitOutcome, resolve_mode, silent_command};

pub fn submit_issue(cfg: &ReporterConfig, auth: &AuthStatus, issue: &BuiltIssue) -> SubmitOutcome {
    let repo = match validate_repo(&cfg.repo) {
        Ok(r) => r,
        Err(e) => {
            return SubmitOutcome {
                success: false,
                method_used: cfg.mode,
                issue_number: None,
                issue_url: None,
                message: e,
                copy_body_to_clipboard: None,
            };
        }
    };

    let effective = resolve_mode(cfg, auth);
    logger::info(&format!(
        "Submitting log issue to {repo} via {:?}",
        effective
    ));

    let outcome = match effective {
        SubmitMode::GitHubToken => submit_via_token(&repo, cfg.github_token.trim(), issue),
        SubmitMode::GitHubCli => submit_via_gh_cli(&repo, issue),
        SubmitMode::RelayWebhook => {
            submit_via_relay(&repo, cfg.relay_url.trim(), cfg.relay_secret.trim(), issue)
        }
        SubmitMode::Browser | SubmitMode::Auto => submit_via_browser(&repo, issue),
    };

    if outcome.success {
        logger::info(&format!("Log report submitted: {}", outcome.message));
    } else {
        logger::warn(&format!("Log report submission failed: {}", outcome.message));
    }
    outcome
}

fn submit_via_token(repo: &str, token: &str, issue: &BuiltIssue) -> SubmitOutcome {
    if token.is_empty() {
        return SubmitOutcome {
            success: false,
            method_used: SubmitMode::GitHubToken,
            issue_number: None,
            issue_url: None,
            message: "No GitHub Token configured in Settings.".into(),
            copy_body_to_clipboard: None,
        };
    }

    let url = format!("https://api.github.com/repos/{repo}/issues");
    let payload = json!({
        "title": issue.title,
        "body": issue.body,
        "labels": issue.labels,
    });
    let payload_str = serde_json::to_string(&payload).unwrap_or_default();

    let call = ureq::post(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .header("Accept", "application/vnd.github+json")
        .header("Content-Type", "application/json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("User-Agent", concat!("Tonebox/", env!("CARGO_PKG_VERSION")))
        .send(&payload_str);

    match call {
        Ok(mut resp) => {
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            let parsed: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let num = parsed["number"].as_u64();
            let html_url = parsed["html_url"].as_str().map(|s| s.to_string());
            SubmitOutcome {
                success: true,
                method_used: SubmitMode::GitHubToken,
                issue_number: num,
                issue_url: html_url,
                message: match num {
                    Some(n) => format!("Issue #{n} created automatically on {repo}!"),
                    None => format!("Issue created automatically on {repo}!"),
                },
                copy_body_to_clipboard: None,
            }
        }
        Err(e) => SubmitOutcome {
            success: false,
            method_used: SubmitMode::GitHubToken,
            issue_number: None,
            issue_url: None,
            message: format!("GitHub API request failed: {e}"),
            copy_body_to_clipboard: None,
        },
    }
}

fn submit_via_gh_cli(repo: &str, issue: &BuiltIssue) -> SubmitOutcome {
    let payload = json!({
        "title": issue.title,
        "body": issue.body,
        "labels": issue.labels,
    });
    match run_gh_issue_api(repo, &payload) {
        Ok((num, url)) => SubmitOutcome {
            success: true,
            method_used: SubmitMode::GitHubCli,
            issue_number: num,
            issue_url: url,
            message: match num {
                Some(n) => format!("Issue #{n} created on {repo} via GitHub CLI!"),
                None => format!("Issue created on {repo} via GitHub CLI!"),
            },
            copy_body_to_clipboard: None,
        },
        Err(err) => {
            if !issue.labels.is_empty() && err.contains("422") {
                let fallback = json!({ "title": issue.title, "body": issue.body });
                if let Ok((num, url)) = run_gh_issue_api(repo, &fallback) {
                    return SubmitOutcome {
                        success: true,
                        method_used: SubmitMode::GitHubCli,
                        issue_number: num,
                        issue_url: url,
                        message: match num {
                            Some(n) => format!("Issue #{n} created on {repo} (without custom labels)."),
                            None => format!("Issue created on {repo}."),
                        },
                        copy_body_to_clipboard: None,
                    };
                }
            }
            SubmitOutcome {
                success: false,
                method_used: SubmitMode::GitHubCli,
                issue_number: None,
                issue_url: None,
                message: format!("GitHub CLI failed: {err}"),
                copy_body_to_clipboard: None,
            }
        }
    }
}

fn run_gh_issue_api(repo: &str, payload: &serde_json::Value) -> Result<(Option<u64>, Option<String>), String> {
    let mut child = silent_command("gh")
        .args(["api", "-X", "POST", &format!("repos/{repo}/issues"), "--input", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot launch gh CLI: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let bytes = serde_json::to_vec(payload).map_err(|e| e.to_string())?;
        stdin.write_all(&bytes).map_err(|e| e.to_string())?;
    }

    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
    Ok((
        parsed["number"].as_u64(),
        parsed["html_url"].as_str().map(|s| s.to_string()),
    ))
}

fn submit_via_relay(repo: &str, relay_url: &str, secret: &str, issue: &BuiltIssue) -> SubmitOutcome {
    if !(relay_url.starts_with("https://") || relay_url.starts_with("http://")) {
        return SubmitOutcome {
            success: false,
            method_used: SubmitMode::RelayWebhook,
            issue_number: None,
            issue_url: None,
            message: "Invalid Relay URL in Settings.".into(),
            copy_body_to_clipboard: None,
        };
    }

    let payload = json!({
        "schema": "tonebox-issue-v1",
        "repo": repo,
        "title": issue.title,
        "body": issue.body,
        "labels": issue.labels,
    });
    let payload_str = serde_json::to_string(&payload).unwrap_or_default();

    let mut req = ureq::post(relay_url)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("User-Agent", concat!("Tonebox/", env!("CARGO_PKG_VERSION")));
    if !secret.is_empty() {
        req = req.header("X-Tonebox-Key", secret);
    }

    match req.send(&payload_str) {
        Ok(mut resp) => {
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            let parsed: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            let num = parsed["number"].as_u64();
            let url = parsed["html_url"]
                .as_str()
                .or_else(|| parsed["url"].as_str())
                .map(|s| s.to_string());
            SubmitOutcome {
                success: true,
                method_used: SubmitMode::RelayWebhook,
                issue_number: num,
                issue_url: url,
                message: match num {
                    Some(n) => format!("Issue #{n} sent via Relay server!"),
                    None => "Logs sent to Relay server!".into(),
                },
                copy_body_to_clipboard: None,
            }
        }
        Err(e) => SubmitOutcome {
            success: false,
            method_used: SubmitMode::RelayWebhook,
            issue_number: None,
            issue_url: None,
            message: format!("Relay request failed: {e}"),
            copy_body_to_clipboard: None,
        },
    }
}

fn submit_via_browser(repo: &str, issue: &BuiltIssue) -> SubmitOutcome {
    let (url, truncated) = build_browser_issue_url(repo, issue);
    match open_url(&url) {
        Ok(()) => SubmitOutcome {
            success: true,
            method_used: SubmitMode::Browser,
            issue_number: None,
            issue_url: Some(url),
            message: if truncated {
                "Opened GitHub in your browser — full logs were copied to your clipboard.".into()
            } else {
                "Opened pre-filled GitHub Issue in your browser — click 'Create' to submit!".into()
            },
            copy_body_to_clipboard: Some(issue.body.clone()),
        },
        Err(e) => SubmitOutcome {
            success: false,
            method_used: SubmitMode::Browser,
            issue_number: None,
            issue_url: Some(url),
            message: format!("Could not open browser ({e}); full report copied to clipboard."),
            copy_body_to_clipboard: Some(issue.body.clone()),
        },
    }
}

pub fn open_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        silent_command("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(url).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(url).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// Opens Tonebox's runtime log in the OS editor. A missing or empty log gets a first line, so the
/// editor never opens a blank file.
pub fn open_log() -> Result<(), String> {
    let path = logger::log_path();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let empty = fs::metadata(&path).map(|m| m.len() == 0).unwrap_or(true);
    if empty {
        fs::write(
            &path,
            format!("=== Tonebox {} log ===\nNothing has been written yet.\n", env!("CARGO_PKG_VERSION")),
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    #[cfg(target_os = "windows")]
    {
        silent_command("cmd")
            .args(["/C", "start", ""])
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Could not open the log: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(&path).spawn().map_err(|e| format!("Could not open the log: {e}"))?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(&path).spawn().map_err(|e| format!("Could not open the log: {e}"))?;
        Ok(())
    }
}

/// Opens Tonebox's log & config folder (`%APPDATA%\tonebox` or `~/.config/tonebox`) in the OS file manager.
pub fn open_logs_folder() -> Result<(), String> {
    let dir = logger::log_dir();
    let _ = fs::create_dir_all(&dir);
    #[cfg(target_os = "windows")]
    {
        silent_command("explorer")
            .arg(&dir)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(&dir).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(&dir).spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn validate_repo(repo: &str) -> Result<String, String> {
    let trimmed = repo.trim().trim_matches('/');
    let Some((owner, name)) = trimmed.split_once('/') else {
        return Err("Repository must be in owner/repo format (e.g. GekkeTovie/tonebox).".into());
    };
    let ok = |s: &str| {
        !s.is_empty()
            && !s.contains('/')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if !ok(owner) || !ok(name) {
        return Err("Invalid repository name (expected e.g. GekkeTovie/tonebox).".into());
    }
    Ok(format!("{owner}/{name}"))
}

pub fn history_from_outcome(repo: &str, title: &str, outcome: &SubmitOutcome) -> HistoryEntry {
    HistoryEntry {
        timestamp_utc: logger::now_utc_string(),
        repo: repo.to_string(),
        title: title.to_string(),
        method: outcome.method_used.short().to_string(),
        issue_number: outcome.issue_number,
        issue_url: outcome.issue_url.clone(),
        success: outcome.success,
        message: outcome.message.clone(),
    }
}

pub const RELAY_WORKER_TEMPLATE: &str = r#"// Cloudflare Worker: Tonebox Log Relay -> GitHub Issues
// Secrets: GITHUB_TOKEN (fine-grained: Issues Read & Write on GekkeTovie/tonebox)
// Optional: RELAY_KEY (shared header X-Tonebox-Key)
export default {
  async fetch(request, env) {
    if (request.method !== "POST") return new Response("Method Not Allowed", { status: 405 });
    if (env.RELAY_KEY && request.headers.get("X-Tonebox-Key") !== env.RELAY_KEY) {
      return new Response("Unauthorized", { status: 401 });
    }
    const data = await request.json();
    const repo = "GekkeTovie/tonebox";
    const resp = await fetch(`https://api.github.com/repos/${repo}/issues`, {
      method: "POST",
      headers: {
        "Authorization": `Bearer ${env.GITHUB_TOKEN}`,
        "Accept": "application/vnd.github+json",
        "User-Agent": "Tonebox-Log-Relay/1.0",
        "Content-Type": "application/json",
      },
      body: JSON.stringify({
        title: String(data.title || "[Auto-Log] Tonebox report").slice(0, 200),
        body: String(data.body || "").slice(0, 60000),
        labels: Array.isArray(data.labels) ? data.labels.slice(0, 5) : ["bug"],
      }),
    });
    const out = await resp.json();
    return new Response(JSON.stringify({ number: out.number, html_url: out.html_url }), {
      status: resp.status,
      headers: { "Content-Type": "application/json" },
    });
  },
};"#;
