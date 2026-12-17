//! Issue formatting for the built-in log reporter.

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::collect::DiagnosticsBundle;
use super::config::ReporterConfig;
use super::redact::{RedactionStats, redact_text};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IssueCategory {
    Crash,
    Playback,
    Spicetify,
    Updater,
    Performance,
    Other,
}

impl IssueCategory {
    pub const ALL: [Self; 6] = [
        Self::Crash,
        Self::Playback,
        Self::Spicetify,
        Self::Updater,
        Self::Performance,
        Self::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Crash => "Crash / Freeze",
            Self::Playback => "Playback / Bridge",
            Self::Spicetify => "Theme / Spicetify",
            Self::Updater => "Updater / Install",
            Self::Performance => "CPU / Memory",
            Self::Other => "Other",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Crash => "crash",
            Self::Playback => "playback",
            Self::Spicetify => "spicetify",
            Self::Updater => "updater",
            Self::Performance => "performance",
            Self::Other => "other",
        }
    }

    pub fn suspected_files(self) -> &'static [&'static str] {
        match self {
            Self::Crash => &["src/main.rs", "src/app.rs", "src/engine.rs"],
            Self::Playback => &["src/bridge.rs", "src/bridge.js", "src/engine.rs"],
            Self::Spicetify => &["src/spicetify.rs", "src/custom.rs"],
            Self::Updater => &["src/updater.rs", "installer/src/main.rs"],
            Self::Performance => &["src/engine.rs", "src/app.rs", "src/images.rs"],
            Self::Other => &["src/app.rs", "src/main.rs"],
        }
    }

    pub fn default_summary(self) -> &'static str {
        match self {
            Self::Crash => "Tonebox crashed or froze unexpectedly",
            Self::Playback => "Spotify bridge or playback stopped responding",
            Self::Spicetify => "Spicetify theme or extension issue",
            Self::Updater => "Tonebox update or installer issue",
            Self::Performance => "High CPU or memory usage in Tonebox",
            Self::Other => "Automatic Tonebox log report",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Blocker,
    Major,
    Minor,
}

impl Severity {
    pub const ALL: [Self; 3] = [Self::Blocker, Self::Major, Self::Minor];

    pub fn label(self) -> &'static str {
        match self {
            Self::Blocker => "High (unusable)",
            Self::Major => "Normal",
            Self::Minor => "Low",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Blocker => "blocker",
            Self::Major => "major",
            Self::Minor => "minor",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ReportDraft {
    pub category: IssueCategory,
    pub severity: Severity,
    pub title: String,
    pub description: String,
    pub steps: String,
}

impl Default for ReportDraft {
    fn default() -> Self {
        Self {
            category: IssueCategory::Playback,
            severity: Severity::Major,
            title: String::new(),
            description: String::new(),
            steps: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BuiltIssue {
    pub title: String,
    pub body: String,
    pub labels: Vec<String>,
    pub redaction_stats: RedactionStats,
    pub included_sections: usize,
}

pub fn build_issue(
    cfg: &ReporterConfig,
    draft: &ReportDraft,
    bundle: &DiagnosticsBundle,
) -> BuiltIssue {
    let mut total_stats = RedactionStats::default();

    let raw_summary = if draft.title.trim().is_empty() {
        draft.category.default_summary().to_string()
    } else {
        draft.title.trim().to_string()
    };
    let (clean_summary, s_stats) = redact_text(&raw_summary, &cfg.redaction);
    total_stats.merge(&s_stats);

    let full_title = format!("[Auto-Log][{}] {}", draft.category.tag(), clean_summary);

    let (clean_desc, d_stats) = redact_text(draft.description.trim(), &cfg.redaction);
    total_stats.merge(&d_stats);

    let (clean_steps, st_stats) = redact_text(draft.steps.trim(), &cfg.redaction);
    total_stats.merge(&st_stats);

    let mut sanitized_sections = Vec::new();
    for sec in &bundle.sections {
        if !sec.included {
            continue;
        }
        let (clean_body, sec_stats) = redact_text(&sec.raw_content, &cfg.redaction);
        total_stats.merge(&sec_stats);
        let clean_sub = redact_text(&sec.subtitle, &cfg.redaction).0;
        sanitized_sections.push((sec.title.clone(), clean_sub, clean_body));
    }

    let suspected = draft.category.suspected_files();
    let meta_json = json!({
        "schema": "tonebox-issue-v1",
        "repo": cfg.repo,
        "category": draft.category.tag(),
        "severity": draft.severity.tag(),
        "collected_at_utc": bundle.collected_at_utc,
        "environment": {
            "os": bundle.os_name,
            "arch": bundle.arch,
            "tonebox_version": bundle.tonebox_version,
            "spicetify_theme": bundle.spicetify_theme,
            "spicetify_scheme": bundle.spicetify_scheme,
            "bridge_port": bundle.bridge_port,
            "bridge_reachable": bundle.bridge_reachable
        },
        "suspected_files": suspected,
        "privacy": {
            "redacted_items": total_stats.total(),
            "usernames": total_stats.usernames,
            "tokens": total_stats.tokens,
            "emails": total_stats.emails,
            "ips": total_stats.ips
        }
    });

    let mut md = String::with_capacity(4096);
    md.push_str("## Summary\n\n");
    if clean_desc.is_empty() {
        md.push_str("_Submitted with 1 click from Tonebox built-in Log Reporter._\n\n");
    } else {
        md.push_str(&clean_desc);
        md.push_str("\n\n");
    }

    if !clean_steps.is_empty() {
        md.push_str("### Steps to reproduce\n\n");
        md.push_str(&clean_steps);
        md.push_str("\n\n");
    }

    md.push_str("## AI-Agent Context (`tonebox-issue-v1`)\n\n");
    md.push_str("```json\n");
    md.push_str(&serde_json::to_string_pretty(&meta_json).unwrap_or_default());
    md.push_str("\n```\n\n");

    md.push_str("## Collected Logs\n\n");
    for (title, subtitle, content) in &sanitized_sections {
        md.push_str(&format!(
            "<details>\n<summary><strong>{}</strong> — {}</summary>\n\n```text\n{}\n```\n\n</details>\n\n",
            escape_html(title),
            escape_html(subtitle),
            content.trim()
        ));
    }

    if cfg.include_ai_hints {
        md.push_str("## AI-Agent Fix Checklist\n\n");
        md.push_str(&format!(
            "- **Suspected source files:** {}\n",
            suspected.iter().map(|f| format!("`{f}`")).collect::<Vec<_>>().join(", ")
        ));
        md.push_str("- Inspect the `tonebox-issue-v1` metadata and log sections above to identify the root cause.\n");
        md.push_str("- Add or update a targeted unit test covering the failure mode.\n");
        md.push_str("- Implement the smallest safe fix and open a PR referencing this issue.\n");
    }

    if md.len() > 60_000 {
        let mut cut = 59_500;
        while !md.is_char_boundary(cut) && cut > 0 {
            cut -= 1;
        }
        md.truncate(cut);
        md.push_str("\n\n...(truncated for GitHub issue length limit)...\n");
    }

    let mut labels = cfg.parsed_labels();
    if labels.is_empty() {
        labels.push("bug".into());
    }

    BuiltIssue {
        title: full_title,
        body: md,
        labels,
        redaction_stats: total_stats,
        included_sections: sanitized_sections.len(),
    }
}

pub fn build_browser_issue_url(repo: &str, issue: &BuiltIssue) -> (String, bool) {
    let clean_repo = repo.trim().trim_matches('/');
    let labels_joined = issue.labels.join(",");
    let mut body_for_url = issue.body.clone();
    let mut truncated = false;
    if body_for_url.len() > 3_200 {
        let mut cut = 3_000;
        while !body_for_url.is_char_boundary(cut) && cut > 0 {
            cut -= 1;
        }
        body_for_url.truncate(cut);
        body_for_url.push_str(
            "\n\n---\n> Full logs were copied to your clipboard — paste them here (Ctrl+V) if any lines were trimmed.\n",
        );
        truncated = true;
    }

    let url = format!(
        "https://github.com/{clean_repo}/issues/new?title={}&labels={}&body={}",
        percent_encode(&issue.title),
        percent_encode(&labels_joined),
        percent_encode(&body_for_url)
    );
    (url, truncated)
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encoding_escapes_reserved_and_non_ascii_bytes() {
        assert_eq!(percent_encode("a b&c/d?é"), "a%20b%26c%2Fd%3F%C3%A9");
    }

    #[test]
    fn browser_issue_url_encodes_fields() {
        let issue = BuiltIssue {
            title: "Crash & freeze?".into(),
            body: "line one\nline two".into(),
            labels: vec!["bug".into(), "auto-log".into()],
            redaction_stats: RedactionStats::default(),
            included_sections: 1,
        };
        let (url, truncated) = build_browser_issue_url("/GekkeTovie/tonebox/", &issue);
        assert!(!truncated);
        assert_eq!(
            url,
            "https://github.com/GekkeTovie/tonebox/issues/new?title=Crash%20%26%20freeze%3F&labels=bug%2Cauto-log&body=line%20one%0Aline%20two"
        );
    }

    #[test]
    fn browser_issue_url_truncates_long_bodies() {
        let issue = BuiltIssue {
            title: "Long log".into(),
            body: "x".repeat(3_500),
            labels: vec!["bug".into()],
            redaction_stats: RedactionStats::default(),
            included_sections: 1,
        };
        let (url, truncated) = build_browser_issue_url("GekkeTovie/tonebox", &issue);
        assert!(truncated);
        let body = url.split("&body=").nth(1).expect("body parameter");
        assert!(body.contains("Full%20logs%20were%20copied%20to%20your%20clipboard"));
        assert_eq!(body.matches('x').count(), 3_000);
    }
}
