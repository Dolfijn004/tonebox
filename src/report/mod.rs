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
}

