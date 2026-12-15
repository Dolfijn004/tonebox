//! Diagnostics collection for the built-in log reporter.

use std::collections::BTreeMap;
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::logger;

use super::config::silent_command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionStatus {
    Ok,
    Warning,
    Missing,
}

#[derive(Clone, Debug)]
pub struct LogSection {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub status: SectionStatus,
    pub included: bool,
    pub raw_content: String,
    pub source_path: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DiagnosticsBundle {
    pub collected_at_utc: String,
    pub os_name: String,
    pub arch: String,
    pub tonebox_version: String,
    pub spicetify_theme: String,
    pub spicetify_scheme: String,
    pub bridge_port: u16,
    pub bridge_reachable: bool,
    pub sections: Vec<LogSection>,
}

impl Default for DiagnosticsBundle {
    fn default() -> Self {
        Self {
            collected_at_utc: logger::now_utc_string(),
            os_name: os_display_name(),
            arch: std::env::consts::ARCH.into(),
            tonebox_version: env!("CARGO_PKG_VERSION").into(),
            spicetify_theme: "default".into(),
            spicetify_scheme: "default".into(),
            bridge_port: 9222,
            bridge_reachable: false,
            sections: Vec::new(),
        }
    }
}

pub fn collect_diagnostics(bridge_port: u16, conn_summary: &str) -> DiagnosticsBundle {
    let config_dir = logger::log_dir();
    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("tonebox");
    let spicetify_cfg = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("spicetify")
        .join("config-xpui.ini");

    let mut bundle = DiagnosticsBundle {
        collected_at_utc: logger::now_utc_string(),
        os_name: os_display_name(),
        arch: std::env::consts::ARCH.into(),
        tonebox_version: env!("CARGO_PKG_VERSION").into(),
        bridge_port,
        ..Default::default()
    };

    // 1. Live Tonebox runtime & crash logs
    let runtime_log_sec = collect_tonebox_runtime_logs();

    // 2. Tonebox settings & custom CSS/JS
    let (s_theme, s_scheme, settings_sec) = collect_tonebox_settings(&config_dir, &cache_dir);

    // 3. Spicetify config & extensions
    let (sp_theme, sp_scheme, sp_sec) = collect_spicetify(&spicetify_cfg);
    bundle.spicetify_theme = if !sp_theme.is_empty() {
        sp_theme
    } else if !s_theme.is_empty() {
        s_theme
    } else {
        "default".into()
    };
    bundle.spicetify_scheme = if !sp_scheme.is_empty() {
        sp_scheme
    } else if !s_scheme.is_empty() {
        s_scheme
    } else {
        "default".into()
    };

    // 4. Environment & Spotify bridge diagnostics
    let addr = SocketAddr::from(([127, 0, 0, 1], bridge_port));
    let bridge_ok = TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok();
    bundle.bridge_reachable = bridge_ok;
    let env_sec = collect_environment_section(&bundle, conn_summary);

    // 5. OS Crash / Application Event logs (Windows)
    let os_sec = collect_os_crash_logs();

    bundle.sections = vec![runtime_log_sec, env_sec, settings_sec, sp_sec, os_sec];
    bundle
}

fn collect_tonebox_runtime_logs() -> LogSection {
    let mut parts = Vec::new();
    let mut has_crash = false;

    let crash_path = logger::crash_log_path();
    if let Ok(crash) = fs::read_to_string(&crash_path) {
        if !crash.trim().is_empty() {
            has_crash = true;
            parts.push(format!(
                "=== tonebox-crash.log ===\n{}",
                tail_lines(&crash, 120, 10_000)
            ));
        }
    }

    let log_path = logger::log_path();
    if let Ok(disk_log) = fs::read_to_string(&log_path) {
        if !disk_log.trim().is_empty() {
            parts.push(format!(
                "=== tonebox.log (recent) ===\n{}",
                tail_lines(&disk_log, 220, 18_000)
            ));
        }
    } else {
        let mem = logger::recent_session_log();
        if !mem.trim().is_empty() {
            parts.push(format!("=== Active session log ===\n{mem}"));
        }
    }

    if parts.is_empty() {
        return LogSection {
            id: "tonebox_log".into(),
            title: "Tonebox Runtime & Crash Logs".into(),
            subtitle: "Session active (no errors recorded yet)".into(),
            status: SectionStatus::Ok,
            included: true,
            raw_content: "No log lines written yet in this session.".into(),
            source_path: Some(log_path.display().to_string()),
        };
    }

    let body = parts.join("\n\n");
    let line_count = body.lines().count();
    LogSection {
        id: "tonebox_log".into(),
        title: "Tonebox Runtime & Crash Logs".into(),
        subtitle: if has_crash {
            format!("Crash log found · {line_count} lines")
        } else {
            format!("{line_count} recent runtime lines")
        },
        status: if has_crash { SectionStatus::Warning } else { SectionStatus::Ok },
        included: true,
        raw_content: body,
        source_path: Some(log_path.display().to_string()),
    }
}

fn collect_environment_section(bundle: &DiagnosticsBundle, conn_summary: &str) -> LogSection {
    let mut lines = vec![
        format!("Tonebox version: {}", bundle.tonebox_version),
        format!("OS: {} ({})", bundle.os_name, bundle.arch),
        format!("Collected (UTC): {}", bundle.collected_at_utc),
        format!("Bridge state: {conn_summary}"),
        format!(
            "Spotify CDP bridge (127.0.0.1:{}): {}",
            bundle.bridge_port,
            if bundle.bridge_reachable { "reachable" } else { "unreachable" }
        ),
        format!("Theme: {} ({})", bundle.spicetify_theme, bundle.spicetify_scheme),
    ];

    #[cfg(target_os = "windows")]
    if let Ok(out) = silent_command("tasklist").args(["/FO", "CSV", "/NH"]).output() {
        let text = String::from_utf8_lossy(&out.stdout);
        let matching: Vec<String> = text
            .lines()
            .filter(|l| {
                let low = l.to_ascii_lowercase();
                low.contains("tonebox.exe") || low.contains("spotify.exe")
            })
            .take(12)
            .map(|l| l.trim().to_string())
            .collect();
        if !matching.is_empty() {
            lines.push("\n--- Active processes ---".into());
            lines.extend(matching);
        }
    }

    LogSection {
        id: "environment".into(),
        title: "System & Spotify Bridge".into(),
        subtitle: format!(
            "{} · v{} · Bridge {}",
            bundle.os_name,
            bundle.tonebox_version,
            if bundle.bridge_reachable { "online" } else { "offline" }
        ),
        status: if bundle.bridge_reachable {
            SectionStatus::Ok
        } else {
            SectionStatus::Warning
        },
        included: true,
        raw_content: lines.join("\n"),
        source_path: None,
    }
}

fn collect_tonebox_settings(config_dir: &Path, cache_dir: &Path) -> (String, String, LogSection) {
    let settings_path = config_dir.join("settings.json");
    let mut theme = String::new();
    let mut scheme = String::new();
    let mut lines = Vec::new();
    let mut status = SectionStatus::Ok;

    match fs::read_to_string(&settings_path) {
        Ok(content) => {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(t) = val.get("theme").and_then(|v| v.as_str()) {
                    theme = t.to_string();
                }
                if let Some(s) = val.get("scheme").and_then(|v| v.as_str()) {
                    scheme = s.to_string();
                }
                lines.push("--- settings.json ---".into());
                lines.push(serde_json::to_string_pretty(&val).unwrap_or(content));
            } else {
                status = SectionStatus::Warning;
                lines.push("--- settings.json (invalid JSON) ---".into());
                lines.push(tail_lines(&content, 60, 6_000));
            }
        }
        Err(_) => {
            status = SectionStatus::Missing;
            lines.push("settings.json not found yet (using defaults).".into());
        }
    }

    for custom_file in ["custom.css", "custom.js"] {
        let p = config_dir.join(custom_file);
        if let Ok(meta) = fs::metadata(&p) {
            lines.push(format!("\n{custom_file}: present ({} bytes)", meta.len()));
            if let Ok(body) = fs::read_to_string(&p) {
                if !body.trim().is_empty() {
                    lines.push(tail_lines(&body, 30, 2_500));
                }
            }
        }
    }

    let session_path = cache_dir.join("session.json");
    if let Ok(meta) = fs::metadata(&session_path) {
        lines.push(format!("\nsession.json cache: {:.1} KB", meta.len() as f64 / 1024.0));
    }

    let subtitle = if !theme.is_empty() {
        format!("Theme: {theme} ({})", if scheme.is_empty() { "default" } else { &scheme })
    } else if status == SectionStatus::Missing {
        "Default settings".into()
    } else {
        "Loaded settings.json".into()
    };

    let section = LogSection {
        id: "settings".into(),
        title: "Tonebox Settings & Custom CSS/JS".into(),
        subtitle,
        status,
        included: true,
        raw_content: lines.join("\n"),
        source_path: Some(settings_path.display().to_string()),
    };
    (theme, scheme, section)
}

fn collect_spicetify(config_path: &Path) -> (String, String, LogSection) {
    let mut theme = String::new();
    let mut scheme = String::new();
    let mut lines = Vec::new();
    let mut status = SectionStatus::Ok;

    if let Ok(out) = silent_command("spicetify").arg("-v").output() {
        if out.status.success() {
            let ver = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !ver.is_empty() {
                lines.push(format!("Spicetify CLI version: {ver}"));
            }
        }
    }

    match fs::read_to_string(config_path) {
        Ok(content) => {
            let mut kv = BTreeMap::new();
            for line in content.lines() {
                let l = line.trim();
                if l.is_empty() || l.starts_with(';') || l.starts_with('#') || l.starts_with('[') {
                    continue;
                }
                if let Some((k, v)) = l.split_once('=') {
                    kv.insert(k.trim().to_string(), v.trim().to_string());
                }
            }
            if let Some(t) = kv.get("current_theme") {
                theme = t.clone();
            }
            if let Some(s) = kv.get("color_scheme") {
                scheme = s.clone();
            }
            lines.push("--- config-xpui.ini ---".into());
            lines.push(tail_lines(&content, 100, 10_000));
        }
        Err(_) => {
            status = SectionStatus::Warning;
            lines.push("Spicetify config-xpui.ini not found.".into());
        }
    }

    let subtitle = if status == SectionStatus::Ok {
        format!("Theme: {}", if theme.is_empty() { "default" } else { &theme })
    } else {
        "Spicetify config not found".into()
    };

    let sec = LogSection {
        id: "spicetify".into(),
        title: "Spicetify Config & Extensions".into(),
        subtitle,
        status,
        included: true,
        raw_content: lines.join("\n"),
        source_path: Some(config_path.display().to_string()),
    };
    (theme, scheme, sec)
}

fn collect_os_crash_logs() -> LogSection {
    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = silent_command("wevtutil")
            .args([
                "qe",
                "Application",
                "/q:*[System[(Level=1 or Level=2)]]",
                "/c:30",
                "/rd:true",
                "/f:text",
            ])
            .output()
        {
            if output.status.success() {
                let raw = String::from_utf8_lossy(&output.stdout);
                let mut matched = Vec::new();
                for block in raw.split("Event[") {
                    let lower = block.to_ascii_lowercase();
                    if lower.contains("tonebox") || lower.contains("spotify") || lower.contains("spicetify") {
                        matched.push(format!("Event[{}", block.trim()));
                        if matched.len() >= 5 {
                            break;
                        }
                    }
                }
                if !matched.is_empty() {
                    return LogSection {
                        id: "os_events".into(),
                        title: "Windows Crash & Error Events".into(),
                        subtitle: format!("{} Tonebox/Spotify event(s) found", matched.len()),
                        status: SectionStatus::Warning,
                        included: true,
                        raw_content: tail_lines(&matched.join("\n\n---\n\n"), 150, 12_000),
                        source_path: Some("Windows Event Viewer -> Application".into()),
                    };
                }
            }
        }
    }

    LogSection {
        id: "os_events".into(),
        title: "OS Crash Logs".into(),
        subtitle: "No recent Tonebox/Spotify OS crashes found".into(),
        status: SectionStatus::Ok,
        included: false,
        raw_content: "No recent Tonebox or Spotify application crashes found in OS event logs.".into(),
        source_path: None,
    }
}

fn tail_lines(text: &str, max_lines: usize, max_bytes: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    let mut joined = lines[start..].join("\n");
    if joined.len() > max_bytes {
        let mut cut = joined.len() - max_bytes;
        while !joined.is_char_boundary(cut) && cut < joined.len() {
            cut += 1;
        }
        joined = format!("...(truncated)...\n{}", &joined[cut..]);
    }
    joined
}

fn os_display_name() -> String {
    match std::env::consts::OS {
        "windows" => "Windows".into(),
        "linux" => "Linux".into(),
        "macos" => "macOS".into(),
        other => other.into(),
    }
}
