//! Built-in one-click GitHub Issue log reporter for Tonebox.

pub mod build;
pub mod collect;
pub mod config;
pub mod redact;
pub mod submit;
pub mod ui;

pub use build::*;
pub use collect::*;
pub use config::*;
pub use redact::*;
pub use submit::*;
pub use ui::ReportState;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_paths_tokens_emails_and_public_ips() {
        let sample = r#"
Path: C:\Users\JanJansen\AppData\Roaming\tonebox\tonebox.log
Auth: Bearer ghp_1234567890abcdefghijklmnop
Contact: jan@example.com
Bridge: 127.0.0.1:9222
Remote: 192.168.1.45
"#;
        let (clean, stats) = redact_text(sample, &RedactionOptions::default());
        assert!(clean.contains(r"C:\Users\<USER>\AppData"));
        assert!(clean.contains("Bearer <TOKEN>"));
        assert!(clean.contains("<EMAIL>"));
        assert!(clean.contains("127.0.0.1:9222"));
        assert!(clean.contains("<IP>"));
        assert!(!clean.contains("JanJansen"));
        assert!(!clean.contains("ghp_123456"));
        assert!(stats.total() >= 4);
    }

    #[test]
    fn builds_ai_ready_issue_with_suspected_files() {
        let cfg = ReporterConfig::default();
        let bundle = DiagnosticsBundle {
            tonebox_version: "0.1.2".into(),
            spicetify_theme: "TOVIE-Prism".into(),
            sections: vec![LogSection {
                id: "tonebox_log".into(),
                title: "Tonebox Runtime & Crash Logs".into(),
                subtitle: "2 lines".into(),
                status: SectionStatus::Ok,
                included: true,
                raw_content: r"Loaded C:\Users\Alice\AppData\Roaming\tonebox\settings.json".into(),
                source_path: None,
            }],
            ..Default::default()
        };
        let draft = ReportDraft {
            category: IssueCategory::Playback,
            severity: Severity::Blocker,
            title: "Play button stays stuck".into(),
            description: "Clicked play and nothing happened.".into(),
            steps: "1. Launch Tonebox\n2. Click Play".into(),
        };
        let built = build_issue(&cfg, &draft, &bundle);
        assert_eq!(built.title, "[Auto-Log][playback] Play button stays stuck");
        assert!(built.body.contains("tonebox-issue-v1"));
        assert!(built.body.contains("src/bridge.rs"));
        assert!(built.body.contains("<USER>"));
        assert!(!built.body.contains("Alice"));
    }

    #[test]
    fn validates_repo_slug() {
        assert_eq!(validate_repo("GekkeTovie/tonebox").unwrap(), "GekkeTovie/tonebox");
        assert!(validate_repo("bad-repo").is_err());
    }

    #[test]
    fn history_from_outcome_records_submission_details() {
        let ok = SubmitOutcome {
            success: true,
            method_used: SubmitMode::GitHubToken,
            issue_number: Some(42),
            issue_url: Some("https://github.com/GekkeTovie/tonebox/issues/42".into()),
            message: "Issue #42 created".into(),
            copy_body_to_clipboard: None,
        };
        let entry = history_from_outcome("GekkeTovie/tonebox", "[Auto-Log] Crash", &ok);
        assert_eq!(entry.repo, "GekkeTovie/tonebox");
        assert_eq!(entry.title, "[Auto-Log] Crash");
        assert_eq!(entry.method, "GitHub API");
        assert_eq!(entry.issue_number, Some(42));
        assert_eq!(entry.issue_url.as_deref(), Some("https://github.com/GekkeTovie/tonebox/issues/42"));
        assert!(entry.success);
        assert_eq!(entry.message, "Issue #42 created");
        assert!(!entry.timestamp_utc.is_empty());

        let failed = SubmitOutcome {
            success: false,
            method_used: SubmitMode::Browser,
            issue_number: None,
            issue_url: None,
            message: "Opened browser".into(),
            copy_body_to_clipboard: Some("body".into()),
        };
        let entry = history_from_outcome("GekkeTovie/tonebox", "[Auto-Log] Playback", &failed);
        assert!(!entry.success);
        assert_eq!(entry.method, "Browser");
        assert_eq!(entry.issue_number, None);
        assert_eq!(entry.issue_url, None);
    }
}

