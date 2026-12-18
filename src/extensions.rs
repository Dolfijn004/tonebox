//! Spicetify extensions: which ones are really installed (their file is in Spicetify's Extensions
//! folder), which ones are only listed, and putting one back or taking it out again.
//!
//! The Marketplace keeps its own list in Spotify's page, together with the link it downloaded each
//! extension from. Tonebox reads that list over the debugging port, so a file that went missing can
//! be put back from the same link. Tonebox never ships another person's extension itself; the one
//! extension it carries is `extensions/webnowplaying.js`, written for Tonebox under its own MIT
//! licence, because the stock one does not work.
//!
//! Every known file has a title, where it comes from, one or two English sentences that say what it
//! does, and where a person switches it. A file Tonebox does not know still gets a row, with the
//! description from its own header.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::Value;

use crate::spicetify::SpicetifySetup;

/// Where an extension comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    /// One of the extensions Spicetify ships.
    Spicetify,
    /// Installed from the Spicetify Marketplace.
    Marketplace,
    /// Written and carried by Tonebox.
    Tonebox,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Origin::Spicetify => "Spicetify",
            Origin::Marketplace => "Marketplace",
            Origin::Tonebox => "Tonebox",
        }
    }
}

/// Where a person switches an extension on, off, or through its own steps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Controls {
    /// Tonebox gives the control itself: the switch on the row, or a button in its own window.
    Here(&'static str),
    /// The control lives inside Spotify. This says where to look, in a few words.
    InSpotify(&'static str),
    /// Nothing to switch on or off anywhere: it runs by itself.
    Nothing,
}

impl Controls {
    /// The one English sentence the row shows under its summary.
    pub fn line(self) -> String {
        fn sentence(prefix: &str, words: &str) -> String {
            format!("{prefix}: {}.", words.trim_end_matches('.'))
        }
        match self {
            Controls::Here(t) => sentence("In Tonebox", t),
            Controls::InSpotify(t) => format!("No Tonebox control. In Spotify: {}.", t.trim_end_matches('.')),
            Controls::Nothing => "No controls in Tonebox, and none in Spotify: it runs by itself.".to_string(),
        }
    }

    /// Tonebox itself gives the person the control.
    pub fn is_here(self) -> bool {
        matches!(self, Controls::Here(_))
    }
}

/// One extension Tonebox knows by name.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub file: &'static str,
    pub title: &'static str,
    pub origin: Origin,
    /// One or two English sentences: what it does, and what Tonebox already does itself.
    pub summary: &'static str,
    /// Where a person switches it.
    pub controls: Controls,
}

/// The extensions Tonebox can name. Any other file Spicetify or the Marketplace lists still gets a
/// row, from the file's own header, so nothing disappears from the page.
pub const KNOWN: &[Known] = &[
    Known {
        file: "autoSkipExplicit.js",
        title: "Auto Skip Explicit",
        origin: Origin::Spicetify,
        summary: "Skips tracks that carry an explicit label. Its switch lives in Spotify's own profile menu.",
        controls: Controls::InSpotify("profile menu > Auto Skip Explicit. That switch is Spotify's, so it is not copied here."),
    },
    Known {
        file: "autoSkipVideo.js",
        title: "Auto Skip Video",
        origin: Origin::Spicetify,
        summary: "Skips video tracks and canvas videos, and goes straight on to the next track.",
        controls: Controls::Nothing,
    },
    Known {
        file: "bookmark.js",
        title: "Bookmark",
        origin: Origin::Spicetify,
        summary: "Saves a track, an album or a playlist, or a moment inside a track, to go back to later.",
        controls: Controls::InSpotify("right-click a track > Bookmark. It has no on/off switch of its own."),
    },
    Known {
        file: "fullAppDisplay.js",
        title: "Full App Display",
        origin: Origin::Tonebox,
        summary: "Tonebox's own full screen: the cover large, with the title, the artist, the progress line and the buttons. Escape closes the view.",
        controls: Controls::Here("the switch on this row, and its button in the player bar, right of the volume bar"),
    },
    Known {
        file: "keyboardShortcut.js",
        title: "Keyboard Shortcut",
        origin: Origin::Spicetify,
        summary: "Adds extra keyboard shortcuts to Spotify, such as navigation and volume. Tonebox has its own shortcuts.",
        controls: Controls::InSpotify("the keyboard only. It has no on/off switch."),
    },
    Known {
        file: "loopyLoop.js",
        title: "Loopy Loop",
        origin: Origin::Spicetify,
        summary: "Sets two points on the progress bar and repeats the piece between them.",
        controls: Controls::InSpotify("a button in the player bar. It has no on/off switch."),
    },
    Known {
        file: "popupLyrics.js",
        title: "Popup Lyrics",
        origin: Origin::Spicetify,
        summary: "Fetches lyrics and shows them in a pop-up inside Spotify's window. Tonebox has its own lyrics page.",
        controls: Controls::InSpotify("a button at the bottom of Spotify's window"),
    },
    Known {
        file: "shuffle+.js",
        title: "Shuffle+",
        origin: Origin::Spicetify,
        summary: "Shuffles the queue truly at random, without the preference Spotify's own shuffle sometimes has.",
        controls: Controls::InSpotify("a button next to Spotify's shuffle button. It has no on/off switch."),
    },
    Known {
        file: "trashbin.js",
        title: "Trashbin",
        origin: Origin::Spicetify,
        summary: "Throws a track away for good, so you never hear it again.",
        controls: Controls::InSpotify("right-click a track > Trashbin. It has no on/off switch of its own."),
    },
    Known {
        file: "webnowplaying.js",
        title: "WebNowPlaying",
        origin: Origin::Tonebox,
        summary: "Sends what Spotify plays to WebNowPlaying on your desktop, such as a Rainmeter skin, and lets it drive the player. Tonebox wrote this version itself.",
        controls: Controls::Here("the switch on this row; you drive the player from WebNowPlaying on your desktop"),
    },
    Known {
        file: "adblock.js",
        title: "adblockify",
        origin: Origin::Marketplace,
        summary: "Blocks ads and puts your account on premium. That changes what Spotify does, so you decide whether to install it.",
        controls: Controls::InSpotify("no switch: once the file runs, it blocks ads by itself."),
    },
    Known {
        file: "ai_band_blocker.js",
        title: "AI Band Blocker",
        origin: Origin::Marketplace,
        summary: "Skips tracks from artists that are listed as made by AI.",
        controls: Controls::InSpotify("profile menu > AI Band Blocker, with its own on/off switch and the confidence threshold. Tonebox does not copy that switch."),
    },
];

/// A warning Tonebox shows in a row when the choice needs care. An adblocker comes from the
/// Spicetify Marketplace, not from Tonebox: the person decides whether to install it.
pub fn notice(file: &str) -> Option<&'static str> {
    if file == "adblock.js" {
        Some("Careful: this is an extension from the Spicetify Marketplace, not a part of Tonebox. It blocks ads and changes your account; you decide whether to install it.")
    } else {
        None
    }
}

/// Tonebox's own WebNowPlaying adapter, kept next to this source and installed when the person
/// asks for it. Written for Tonebox under its MIT licence; no other adapter is copied.
pub const WEB_NOWPLAYING: &str = include_str!("../extensions/webnowplaying.js");

/// Tonebox's own Full App Display, kept next to this source. The view itself is drawn by
/// `fullscreen.rs`; this file is the extension that switches it on in Spotify's page.
pub const FULL_APP_DISPLAY: &str = include_str!("../extensions/fullAppDisplay.js");

/// The file Tonebox itself can write, if an extension has no Marketplace link.
pub fn bundled(file: &str) -> Option<&'static str> {
    match file {
        "webnowplaying.js" => Some(WEB_NOWPLAYING),
        "fullAppDisplay.js" => Some(FULL_APP_DISPLAY),
        _ => None,
    }
}

/// What Tonebox knows about one file.
pub fn known(file: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.file == file)
}

/// The Marketplace download link for an extension Tonebox knows by name, even before the
/// Marketplace has installed it on this PC. The adblocker row needs it so a new person can press
/// Install without first opening Spotify's Marketplace.
pub fn marketplace_url(file: &str) -> Option<&'static str> {
    match file {
        "adblock.js" => Some("https://raw.githubusercontent.com/rxri/spicetify-extensions/main/adblock/adblock.js"),
        _ => None,
    }
}

/// What a row can be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// The file is there and Spicetify loads it.
    On,
    /// The file is there, but Spicetify does not load it.
    Off,
    /// Spotify or the Marketplace lists it, yet its file is gone: nothing of it runs.
    Missing,
}

/// One extension in the list on the Extensions page.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub file: String,
    pub path: Option<PathBuf>,
    /// Spicetify's config lists it.
    pub enabled: bool,
    /// Spotify's running page or Spicetify's config knows the name.
    pub listed: bool,
    /// The person's name for it, or the file name without `.js`.
    pub title: String,
    /// One or two English sentences: what it does.
    pub summary: String,
    /// Where a person switches it: here, inside Spotify, or nowhere.
    pub controls: Controls,
    pub origin: Origin,
    /// Tonebox carries its own file for this one.
    pub bundled: bool,
    /// A warning shown under the summary, when the choice needs care.
    pub notice: Option<&'static str>,
    /// The file on disk is the stock one, while Tonebox carries a better version.
    pub stale: bool,
    /// Where the Marketplace took this file from, when it installed it there, or the known
    /// Marketplace link for a row that was never installed.
    pub url: Option<String>,
}

impl Row {
    /// The file is in Spicetify's Extensions folder, so the extension can run.
    pub fn installed(&self) -> bool {
        self.path.is_some()
    }

    pub fn state(&self) -> State {
        match (self.installed(), self.enabled) {
            (true, true) => State::On,
            (true, false) => State::Off,
            (false, _) => State::Missing,
        }
    }

    /// A listed extension whose file is gone: it needs Install, not a dead row.
    #[cfg(test)]
    pub fn broken(&self) -> bool {
        !self.installed() && self.listed
    }

    /// Whether Tonebox can put the file back itself (the Marketplace's link, or its own file).
    pub fn fixable(&self) -> bool {
        !self.installed() && (self.url.is_some() || self.bundled)
    }

    /// Rows the person has to look at come first: no file, or a file Tonebox can improve.
    pub fn attention(&self) -> bool {
        !self.installed() || self.stale
    }
}

/// Old TOVIE files that are not part of Tonebox and are no longer shipped. If an old config still
/// names one without its file, no dead "Not installed" row is shown for it.
fn retired(file: &str) -> bool {
    matches!(file, "tovie-lean.js" | "tovie-prism.js")
}

/// The list the page shows: every extension Tonebox knows, with its real state.
pub fn rows(setup: &SpicetifySetup, live: &[String], urls: &BTreeMap<String, String>) -> Vec<Row> {
    fn row(file: &str, path: Option<PathBuf>, enabled: bool, listed: bool, description: &str, url: Option<String>) -> Row {
        let url = url.or_else(|| marketplace_url(file).map(str::to_string));
        let k = known(file);
        let own = bundled(file);
        let stale = match (own, path.as_ref().and_then(|p| std::fs::read_to_string(p).ok())) {
            (Some(want), Some(have)) => have.replace("\r\n", "\n") != want.replace("\r\n", "\n"),
            _ => false,
        };
        Row {
            file: file.to_string(),
            path,
            enabled,
            listed,
            title: k.map(|k| k.title.to_string()).unwrap_or_else(|| file.trim_end_matches(".js").to_string()),
            summary: k.map(|k| k.summary.to_string()).unwrap_or_else(|| description.to_string()),
            controls: k.map(|k| k.controls).unwrap_or(Controls::Nothing),
            origin: k.map(|k| k.origin).unwrap_or(Origin::Marketplace),
            bundled: own.is_some(),
            notice: notice(file),
            stale,
            url,
        }
    }
    let mut out: Vec<Row> = setup
        .extensions
        .iter()
        .map(|e| row(&e.file, e.path.clone(), e.enabled_in_config, e.enabled_in_config || live.iter().any(|l| l == &e.file), &e.description, urls.get(&e.file).cloned()))
        .collect();
    for l in live {
        if !out.iter().any(|r| &r.file == l) {
            out.push(row(l, None, false, true, "", urls.get(l).cloned()));
        }
    }
    // The Marketplace keeps its own list: a file that went missing is still a row with Install,
    // even after Spicetify's config stopped naming it.
    for (file, url) in urls {
        if !out.iter().any(|r| &r.file == file) {
            out.push(row(file, None, false, true, "", Some(url.clone())));
        }
    }
    // The adblocker is offered to every person, even before the Marketplace has installed it on
    // this PC: the Marketplace's own link is known, so Install can work.
    for k in KNOWN {
        if marketplace_url(k.file).is_some() && !out.iter().any(|r| r.file == k.file) {
            out.push(row(k.file, None, false, false, "", None));
        }
    }
    out.retain(|r| r.installed() || !retired(&r.file));
    out.sort_by_key(|r| (!r.attention(), !r.installed(), !r.enabled, r.title.to_lowercase()));
    out
}

/// Spicetify's Extensions folder for this person: the one the CLI reads first and the Marketplace
/// writes to.
pub fn dir() -> PathBuf {
    dirs::config_dir().unwrap_or_default().join("spicetify").join("Extensions")
}

/// The newest moment anything that decides which extensions run was written: Spicetify's config
/// (the names it loads) or a file in one of its Extensions folders. A different stamp means the
/// rows, and the buttons that belong to an extension, have to be read again.
pub fn watch_stamp(config: &Path, dirs: &[PathBuf]) -> Option<SystemTime> {
    let mut newest = std::fs::metadata(config).and_then(|m| m.modified()).ok();
    let mut keep = |t: Option<SystemTime>| {
        if let Some(t) = t {
            if newest.is_none_or(|n| t > n) {
                newest = Some(t);
            }
        }
    };
    for dir in dirs {
        keep(std::fs::metadata(dir).and_then(|m| m.modified()).ok());
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                if e.path().extension().and_then(|x| x.to_str()) == Some("js") {
                    keep(e.metadata().and_then(|m| m.modified()).ok());
                }
            }
        }
    }
    newest
}

/// The stamp for this computer's Spicetify setup.
pub fn watch(config: &Path) -> Option<SystemTime> {
    watch_stamp(config, &crate::spicetify::extensions_dirs())
}

/// Whether the setup has to be read again: the stamp moved, or there was none before.
pub fn needs_reload(seen: Option<SystemTime>, now: Option<SystemTime>) -> bool {
    seen != now
}

/// The JavaScript Tonebox runs in Spotify's page to get what the Marketplace installed there.
/// `window.Marketplace.export()` gives every key the Marketplace saved, as JSON text.
pub const MARKETPLACE_JS: &str = "(async()=>{try{const m=window.Marketplace;if(!m||!m.export)return '{}';const e=await m.export();return JSON.stringify(e);}catch(e){return '{}';}})()";

/// Reads the download links out of the Marketplace's own record, keyed by the file name Spicetify
/// saves the extension as (`adblock.js`).
pub fn urls_from_export(export: &Value) -> BTreeMap<String, String> {
    fn as_json(v: &Value) -> Value {
        match v {
            Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
            other => other.clone(),
        }
    }
    let mut out = BTreeMap::new();
    let list = export.get("marketplace:installed-extensions").map(as_json).unwrap_or(Value::Null);
    let Some(items) = list.as_array() else { return out };
    for key in items {
        let Some(key) = key.as_str() else { continue };
        let Some(rec) = export.get(key).map(as_json) else { continue };
        let Some(url) = rec.get("extensionURL").and_then(Value::as_str) else { continue };
        let main = rec.get("manifest").and_then(|m| m.get("main")).and_then(Value::as_str).unwrap_or(url);
        let name = main.rsplit('/').next().unwrap_or(main).trim().to_string();
        if name.ends_with(".js") {
            out.entry(name).or_insert_with(|| url.to_string());
        }
    }
    out
}

/// Reads an extension's source from the link the Marketplace used.
pub fn download(url: &str) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).build().into();
    let mut resp = agent.get(url).call().map_err(|e| format!("The download did not start: {e}"))?;
    let js = resp.body_mut().read_to_string().map_err(|e| format!("The download stopped: {e}"))?;
    if js.trim_start().starts_with('<') {
        return Err("The link gave a web page, not the extension".into());
    }
    if js.trim().is_empty() {
        return Err("The download was empty".into());
    }
    Ok(js)
}

/// Writes an extension into Spicetify's Extensions folder. Spicetify's config entry is set apart,
/// because the CLI writes it.
pub fn install(dir: &Path, file: &str, js: &str) -> Result<PathBuf, String> {
    if !safe_name(file) {
        return Err(format!("{file} is not an extension file name"));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let p = dir.join(file);
    std::fs::write(&p, js).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

/// Takes an extension's file out of Spicetify's Extensions folder. Returns whether it was there.
pub fn remove(dir: &Path, file: &str) -> Result<bool, String> {
    if !safe_name(file) {
        return Err(format!("{file} is not an extension file name"));
    }
    match std::fs::remove_file(dir.join(file)) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", dir.join(file).display())),
    }
}

/// The `spicetify config` command that adds (`true`) or takes out (`false`) one extension. The CLI
/// adds or removes one name per call and leaves the other extensions alone.
pub fn config_command(file: &str, add: bool) -> Vec<String> {
    vec!["config".into(), "extensions".into(), if add { file.to_string() } else { format!("{file}-") }]
}

/// `spicetify apply`: the step that makes Spotify use what the config says.
pub fn apply_command() -> Vec<String> {
    vec!["apply".to_string()]
}

/// The repair for an engine that runs but whose Spicetify part did not load: put Spicetify's own
/// files back, take a fresh backup of them, and patch Spotify once more. `restore` alone leaves
/// Spotify without its patch; `apply` alone patches whatever is on disk, which is how a repeated
/// custom-app block once broke the whole bundle.
pub fn repair_steps() -> Vec<Vec<String>> {
    vec![vec!["restore".into()], vec!["backup".into()], apply_command()]
}

/// The spicetify commands for an extension change: the config line, then apply, so Spotify uses it
/// at once and the person does not have to run anything.
pub fn change_steps(file: &str, add: bool) -> Vec<Vec<String>> {
    vec![config_command(file, add), apply_command()]
}

/// The arguments for one Spicetify step. `-n` (no restart) keeps Spicetify from starting Spotify
/// itself: it would close the engine and start a visible Spotify without Tonebox's debugging port,
/// next to the engine Tonebox starts again, leaving several Spotify processes behind.
/// Quiet mode (`-q`) is never passed: it silences even Spicetify's fatal error, so a failed
/// command used to end with an empty message.
pub fn cli_args(step: &[String]) -> Vec<String> {
    let mut args = vec!["-n".to_string()];
    args.extend(step.iter().cloned());
    args
}

/// Removes the terminal colour codes Spicetify (pterm) puts around its messages.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// The last non-empty line of Spicetify's output without colours or spinner updates.
fn last_line(text: &str) -> Option<String> {
    strip_ansi(text)
        .split(['\r', '\n'])
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .last()
}

/// Why one Spicetify command failed, in one line: the last message it printed, or the exit status
/// when it printed nothing. A failure is never reported as an empty text.
pub fn cli_failure_reason(stdout: &str, stderr: &str, status: &str) -> String {
    if let Some(line) = last_line(stderr).or_else(|| last_line(stdout)) {
        return line;
    }
    if !status.trim().is_empty() {
        return status.trim().to_string();
    }
    "Spicetify stopped without a message".to_string()
}

/// A plain file name inside the Extensions folder, nothing that walks out of it.
fn safe_name(file: &str) -> bool {
    !file.is_empty() && file.ends_with(".js") && !file.contains('/') && !file.contains('\\') && !file.contains("..")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spicetify::Extension;

    #[test]
    fn every_extension_change_applies_spicetify_at_once() {
        for add in [true, false] {
            let steps = super::change_steps("lyrics.js", add);
            assert_eq!(steps.len(), 2, "a change is the config line plus apply");
            assert_eq!(steps[0][0], "config");
            assert_eq!(steps[0][1], "extensions");
            assert!(steps[0][2].starts_with("lyrics.js"), "the config line names the file");
            assert_eq!(steps[1], vec!["apply".to_string()], "the last step is spicetify apply");
        }
    }

    /// The repair puts Spicetify's own files back, takes a fresh backup and patches once more, in
    /// that order: apply alone patches whatever is on disk.
    #[test]
    fn the_repair_restores_backs_up_and_applies_in_that_order() {
        let steps = repair_steps();
        assert_eq!(steps.len(), 3, "restore, backup, apply");
        assert_eq!(steps[0], vec!["restore".to_string()]);
        assert_eq!(steps[1], vec!["backup".to_string()]);
        assert_eq!(steps[2], vec!["apply".to_string()], "the patch comes last");
    }

    /// Every Spicetify step must stop Spicetify from restarting Spotify itself; otherwise a repair
    /// starts a visible Spotify without the debugging port next to Tonebox's engine. Quiet mode
    /// must not be passed either: it hides the failure message.
    #[test]
    fn spicetify_commands_never_restart_spotify_or_hide_errors() {
        for step in repair_steps() {
            let args = cli_args(&step);
            assert_eq!(args.first().map(String::as_str), Some("-n"), "no-restart flag comes first");
            assert!(!args.iter().any(|a| a == "-q"), "quiet mode silences the failure reason");
            assert_eq!(args.last(), step.last());
        }
    }

    /// The old repair ran `spicetify restore -q`: Spicetify exits 1 with both streams empty. The
    /// reason must still say something instead of an empty line.
    #[test]
    fn a_spicetify_failure_with_no_output_still_says_something() {
        let why = cli_failure_reason("", "", "exit code 1");
        assert!(!why.trim().is_empty(), "an empty message must not be shown");
        assert!(why.contains('1'), "the exit status is named: {why}");
    }

    /// Spicetify writes its errors with colours (and progress with carriage returns); the reason
    /// is the readable last line, not the raw escape codes.
    #[test]
    fn a_spicetify_failure_strips_colour_and_spinner_updates() {
        let stdout = "\u{1b}[41;30m\u{1b}[41;30m fatal \u{1b}[0m\u{1b}[0m Spotify version and backup version are mismatched.\n";
        let why = cli_failure_reason(stdout, "", "exit code 1");
        assert_eq!(why, "fatal Spotify version and backup version are mismatched.");
        let stderr = "info Restoring Spotify\r- spinning\r/ spinning\n";
        let why = cli_failure_reason("", stderr, "exit code 1");
        assert_eq!(why, "/ spinning", "the last progress line is used without carriage returns");
    }

    fn setup(files: &[(&str, bool)]) -> SpicetifySetup {
        SpicetifySetup {
            extensions: files
                .iter()
                .map(|(f, on)| Extension { file: f.to_string(), path: Some(PathBuf::from(format!("/x/{f}"))), enabled_in_config: *on, description: String::new() })
                .collect(),
            ..Default::default()
        }
    }

    fn tmp(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("tonebox-ext-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    const ADBLOCK: &str = r#"{"marketplace:installed-extensions":"[\"marketplace:installed:rxri/spicetify-extensions/adblock/adblock.js\"]","marketplace:installed:rxri/spicetify-extensions/adblock/adblock.js":"{\"manifest\":{\"name\":\"adblockify\",\"main\":\"adblock/adblock.js\"},\"extensionURL\":\"https://raw.githubusercontent.com/rxri/spicetify-extensions/main/adblock/adblock.js\"}"}"#;

    /// The case that started this: the Marketplace calls it installed, the file is gone, and the row
    /// must say Install instead of pretending it is there.
    #[test]
    fn a_listed_extension_without_its_file_is_not_installed() {
        let mut urls = BTreeMap::new();
        urls.insert("extra-tools.js".to_string(), "https://example.invalid/extra-tools.js".to_string());
        let list = rows(&SpicetifySetup::default(), &["extra-tools.js".into()], &urls);
        let row = list.iter().find(|r| r.file == "extra-tools.js").expect("the row is listed");
        assert!(!row.installed(), "no file means not installed");
        assert_eq!(row.state(), State::Missing);
        assert!(row.broken(), "the list said installed, so this row is broken");
        assert!(row.fixable(), "the Marketplace link is known, so Install can work");
        assert_eq!(row.url.as_deref(), Some("https://example.invalid/extra-tools.js"));
    }

    /// An adblocker is a normal Marketplace extension: its row explains what it changes and offers
    /// Install from the Marketplace link. Tonebox does not ship it and never turns it on by itself.
    #[test]
    fn an_adblocker_is_offered_like_any_marketplace_extension() {
        let mut urls = BTreeMap::new();
        urls.insert("adblock.js".to_string(), "https://example.invalid/adblock.js".to_string());
        let list = rows(&SpicetifySetup::default(), &[], &urls);
        let row = list.iter().find(|r| r.file == "adblock.js").expect("the adblock row");
        assert!(row.fixable(), "the Marketplace link must make Install work");
        assert!(!row.bundled, "Tonebox does not carry an adblocker of its own");
        assert!(row.summary.contains("ads") && row.summary.contains("you decide"), "the row says what it changes and who decides");
        let note = row.notice.expect("the row warns about the choice");
        assert!(note.contains("Spicetify Marketplace") && note.contains("you decide"), "the warning names the source and the choice");
    }

    /// A new person does not have the Marketplace record yet. The adblocker row still appears with
    /// Install, using the public link of the Marketplace extension, and Tonebox still carries no
    /// adblocker of its own.
    #[test]
    fn the_adblocker_is_offered_before_the_marketplace_installed_it() {
        let list = rows(&SpicetifySetup::default(), &[], &BTreeMap::new());
        let row = list.iter().find(|r| r.file == "adblock.js").expect("the adblock row is there for a new person");
        assert_eq!(row.state(), State::Missing);
        assert!(!row.installed());
        assert!(!row.bundled, "Tonebox does not carry an adblocker of its own");
        assert!(row.fixable(), "Install must be offered");
        assert_eq!(
            row.url.as_deref(),
            Some("https://raw.githubusercontent.com/rxri/spicetify-extensions/main/adblock/adblock.js"),
            "the row uses the Marketplace extension's own link"
        );
        assert!(row.notice.is_some(), "the row still warns about the choice");
        let v: Value = serde_json::from_str(ADBLOCK).unwrap();
        let urls = urls_from_export(&v);
        assert_eq!(
            row.url.as_deref(),
            urls.get("adblock.js").map(String::as_str),
            "the fallback link is the same link the Marketplace records"
        );
    }

    /// The Marketplace alone can name an extension: its row offers Install even when Spicetify's
    /// config no longer lists it.
    #[test]
    fn a_marketplace_extension_without_a_file_is_listed_with_install() {
        let mut urls = BTreeMap::new();
        urls.insert("extra-tools.js".to_string(), "https://example.invalid/extra-tools.js".to_string());
        let list = rows(&SpicetifySetup::default(), &[], &urls);
        let row = list.iter().find(|r| r.file == "extra-tools.js").expect("the Marketplace row");
        assert_eq!(row.state(), State::Missing);
        assert!(row.fixable(), "Install must be offered");
    }

    /// A row with its file in place shows as installed, and its link (if any) is ignored.
    #[test]
    fn a_file_in_the_folder_shows_as_installed() {
        let list = rows(&setup(&[("autoSkipVideo.js", true)]), &["autoSkipVideo.js".into()], &BTreeMap::new());
        let row = list.iter().find(|r| r.file == "autoSkipVideo.js").expect("row");
        assert!(row.installed());
        assert_eq!(row.state(), State::On);
        assert!(!row.broken());
        assert!(!row.fixable());
        assert!(row.summary.contains("video"), "the summary is on the row");
    }

    /// The two old TOVIE files are gone from Spicetify's config and are not carried by Tonebox.
    /// A stale config entry must not leave a dead "Not installed" row on the page.
    #[test]
    fn retired_tovie_files_do_not_leave_dead_rows() {
        let mut s = SpicetifySetup::default();
        s.extensions = vec![
            Extension { file: "tovie-lean.js".into(), path: None, enabled_in_config: true, description: String::new() },
            Extension { file: "tovie-prism.js".into(), path: None, enabled_in_config: true, description: String::new() },
        ];
        let list = rows(&s, &[], &BTreeMap::new());
        assert!(list.iter().all(|r| r.file != "tovie-lean.js" && r.file != "tovie-prism.js"), "no dead rows for retired files");
    }

    /// The Install button writes the file, and the next look at the list says installed.
    #[test]
    fn the_install_button_puts_the_file_back() {
        let dir = tmp("install");
        assert!(!dir.exists());
        let p = install(&dir, "extra-tools.js", "// extra\n").expect("install");
        assert!(p.exists() && p.ends_with("extra-tools.js"));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "// extra\n");
        let list = rows(&setup(&[("extra-tools.js", true)]), &["extra-tools.js".into()], &BTreeMap::new());
        let row = list.iter().find(|r| r.file == "extra-tools.js").expect("row");
        assert_eq!(row.state(), State::On);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Remove button deletes the file; the row falls back to Missing so Install comes back.
    #[test]
    fn the_remove_button_takes_the_file_out() {
        let dir = tmp("remove");
        let file = "extra-tools.js";
        install(&dir, file, "// extra\n").expect("install");
        assert_eq!(remove(&dir, file), Ok(true));
        assert!(!dir.join(file).exists());
        assert_eq!(remove(&dir, file), Ok(false), "a second Remove is harmless");
        let list = rows(&SpicetifySetup::default(), &[file.into()], &BTreeMap::new());
        let row = list.iter().find(|r| r.file == file).expect("row");
        assert_eq!(row.state(), State::Missing);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Marketplace export gives the link for the file name Spicetify saves.
    #[test]
    fn the_marketplace_export_gives_the_link_for_each_file() {
        let v: Value = serde_json::from_str(ADBLOCK).unwrap();
        let urls = urls_from_export(&v);
        assert_eq!(urls.get("adblock.js").map(String::as_str), Some("https://raw.githubusercontent.com/rxri/spicetify-extensions/main/adblock/adblock.js"));
    }

    /// The Marketplace sometimes saves `./dist/file.js` as the file: the plain name still matches.
    #[test]
    fn a_main_path_with_a_folder_keeps_only_the_file_name() {
        let v: Value = serde_json::from_str(
            r#"{"marketplace:installed-extensions":["k"],"k":{"manifest":{"main":"./dist/ai_band_blocker.js"},"extensionURL":"https://example.invalid/dist/ai_band_blocker.js"}}"#,
        )
        .unwrap();
        assert_eq!(urls_from_export(&v).get("ai_band_blocker.js").map(String::as_str), Some("https://example.invalid/dist/ai_band_blocker.js"));
    }

    /// Install and Remove only touch a plain file name inside the folder.
    #[test]
    fn a_name_that_walks_out_of_the_folder_is_refused() {
        let dir = tmp("unsafe");
        assert!(install(&dir, "../evil.js", "x").is_err());
        assert!(install(&dir, "C:\\evil.js", "x").is_err());
        assert!(install(&dir, "adblock.txt", "x").is_err());
        assert!(remove(&dir, "sub/adblock.js").is_err());
    }

    /// Install and Remove hand the CLI one name, in the form the CLI reads (`name-` takes it out).
    #[test]
    fn the_install_and_remove_commands_name_one_file() {
        assert_eq!(config_command("adblock.js", true), vec!["config", "extensions", "adblock.js"]);
        assert_eq!(config_command("adblock.js", false), vec!["config", "extensions", "adblock.js-"]);
    }

    /// Every named extension has a real title and an English summary, and the list covers the stock
    /// set, the two Marketplace rows and our own adapter.
    #[test]
    fn every_known_extension_has_a_title_and_an_english_summary() {
        for k in KNOWN {
            assert!(k.file.ends_with(".js"), "{} is a file name", k.file);
            assert!(!k.title.is_empty(), "{} has a title", k.file);
            assert!(k.summary.len() > 30, "{} has a real summary", k.file);
            assert!(k.summary.ends_with('.'), "{} ends its summary with a full stop", k.file);
            let line = k.controls.line();
            assert!(
                !k.summary.contains(" het ") && !k.summary.contains(" van ") && !k.summary.contains(" je ") && !line.contains(" het ") && !line.contains(" van ") && !line.contains(" je "),
                "{} is written in English, not Dutch",
                k.file
            );
        }
        for file in [
            "autoSkipExplicit.js",
            "autoSkipVideo.js",
            "bookmark.js",
            "fullAppDisplay.js",
            "keyboardShortcut.js",
            "loopyLoop.js",
            "popupLyrics.js",
            "shuffle+.js",
            "trashbin.js",
            "webnowplaying.js",
            "adblock.js",
            "ai_band_blocker.js",
        ] {
            assert!(known(file).is_some(), "{file} is named");
        }
        assert!(known("tovie-lean.js").is_none() && known("tovie-prism.js").is_none(), "retired files are not advertised");
        assert_eq!(known("webnowplaying.js").map(|k| k.origin), Some(Origin::Tonebox));
        assert_eq!(known("fullAppDisplay.js").map(|k| k.origin), Some(Origin::Tonebox));
    }

    /// Every named extension says where a person switches it. The five that own a switch inside
    /// Spotify say plainly that Tonebox has no control for them and where to look instead.
    #[test]
    fn every_known_extension_says_where_it_is_switched() {
        for k in KNOWN {
            let line = k.controls.line();
            assert!(
                line.starts_with("In Tonebox:") || line.starts_with("No Tonebox control. In Spotify:") || line.starts_with("No controls in Tonebox"),
                "{} says where it is switched: {line}",
                k.file
            );
            assert!(line.ends_with('.'), "{} ends its line with a full stop", k.file);
        }
        for (file, place) in [
            ("autoSkipExplicit.js", "profile menu"),
            ("ai_band_blocker.js", "AI Band Blocker"),
            ("shuffle+.js", "shuffle"),
            ("trashbin.js", "Trashbin"),
            ("bookmark.js", "Bookmark"),
        ] {
            let controls = known(file).expect("named").controls;
            assert!(!controls.is_here(), "{file} is not switched from Tonebox");
            assert!(controls.line().starts_with("No Tonebox control."), "{file} says Tonebox has no control: {}", controls.line());
            assert!(controls.line().contains(place), "{file} says where to look: {}", controls.line());
        }
        assert!(known("fullAppDisplay.js").expect("named").controls.is_here(), "Full App Display has its switch on its row");
    }

    /// A file Tonebox does not know still gets a row, and that row says honestly that there is
    /// nothing to switch.
    #[test]
    fn an_unknown_file_says_there_is_nothing_to_switch() {
        let list = rows(&SpicetifySetup::default(), &["extra-tools.js".into()], &BTreeMap::new());
        let row = list.iter().find(|r| r.file == "extra-tools.js").expect("row");
        assert_eq!(row.controls, Controls::Nothing);
        assert!(row.controls.line().contains("No controls in Tonebox"), "the row says so in plain words");
    }

    /// Full App Display is Tonebox's own extension: its row says so, and Tonebox's own file is
    /// enough to put it back when the file is gone.
    #[test]
    fn full_app_display_is_tonebox_own_extension() {
        let list = rows(&SpicetifySetup::default(), &["fullAppDisplay.js".into()], &BTreeMap::new());
        let row = list.iter().find(|r| r.file == "fullAppDisplay.js").expect("the Full App Display row");
        assert_eq!(row.origin, Origin::Tonebox);
        assert!(row.bundled && row.fixable(), "Tonebox carries its own file");
        assert!(row.summary.contains("full screen"), "the row says what it does");
    }

    /// WebNowPlaying has no Marketplace link on this PC. Tonebox's own file must be enough to put it
    /// back, and the row must say so.
    #[test]
    fn webnowplaying_can_be_put_back_without_a_marketplace_link() {
        let list = rows(&SpicetifySetup::default(), &["webnowplaying.js".into()], &BTreeMap::new());
        let row = list.iter().find(|r| r.file == "webnowplaying.js").expect("the WebNowPlaying row");
        assert!(row.bundled);
        assert!(row.fixable(), "Tonebox carries its own file");
        assert!(row.url.is_none());
    }

    /// A stock WebNowPlaying file differs from the one Tonebox carries, so the row offers an update.
    #[test]
    fn a_stock_webnowplaying_file_is_marked_for_update() {
        let dir = tmp("stale");
        install(&dir, "webnowplaying.js", "// the stock adapter\n").expect("install");
        let mut s = setup(&[("webnowplaying.js", true)]);
        s.extensions[0].path = Some(dir.join("webnowplaying.js"));
        let list = rows(&s, &[], &BTreeMap::new());
        let row = list.iter().find(|r| r.file == "webnowplaying.js").expect("the WebNowPlaying row");
        assert!(row.stale, "the row knows its file is not Tonebox's version");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Our adapter is small, reconnects with a growing wait, and clears its timer: it must not become
    /// a loop that burns CPU when nothing listens.
    /// This test checks the bundled text only, not JavaScript syntax or runtime behaviour.
    #[test]
    fn the_bundled_adapter_waits_between_tries() {
        assert!(WEB_NOWPLAYING.len() < 16_000, "the adapter stays small");
        assert!(WEB_NOWPLAYING.contains("MAX_WAIT_MS = 30000"));
        assert!(WEB_NOWPLAYING.contains("clearInterval(tick)"));
        assert!(WEB_NOWPLAYING.contains("clearTimeout(retry)"));
        assert!(WEB_NOWPLAYING.contains("window.__toneboxWebNowPlaying"));
        assert!(!WEB_NOWPLAYING.contains("reconnectAttempts +="), "the stock adapter's runaway counter is gone");
    }

    /// Runs `node --check` on both bundled scripts when Node is installed; without Node it does nothing.
    #[test]
    fn bundled_scripts_parse_when_node_is_available() {
        let Ok(version) = std::process::Command::new("node").arg("--version").output() else {
            return;
        };
        if !version.status.success() {
            return;
        }
        for (name, js) in [
            (crate::fullscreen::FILE, bundled(crate::fullscreen::FILE).expect("full app display")),
            ("webnowplaying.js", WEB_NOWPLAYING),
        ] {
            let path = std::env::temp_dir().join(format!("tonebox-js-check-{}-{name}", std::process::id()));
            std::fs::write(&path, js).expect("write temporary script");
            let out = std::process::Command::new("node").arg("--check").arg(&path).output().expect("run node --check");
            let _ = std::fs::remove_file(&path);
            assert!(
                out.status.success(),
                "{name} does not parse: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }

    /// A file that appears in an Extensions folder moves the stamp, so the page and the buttons
    /// read the list again without a restart. The same stamp does not reload twice.
    #[test]
    fn a_new_extension_file_is_noticed_at_once() {
        let dir = tmp("watch");
        std::fs::create_dir_all(&dir).expect("the folder");
        let config = dir.join("config-xpui.ini");
        std::fs::write(&config, "[AdditionalOptions]\nextensions = \n").expect("the config");
        let first = watch_stamp(&config, std::slice::from_ref(&dir));
        assert!(first.is_some(), "the config alone gives a stamp");
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(dir.join("new-one.js"), "// new\n").expect("the file");
        let second = watch_stamp(&config, std::slice::from_ref(&dir));
        assert!(needs_reload(first, second), "a new file means the list is read again");
        assert!(!needs_reload(second, second), "the same stamp does not reload twice");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Turning an extension on shows the button that belongs to it, and turning it off takes the
    /// button away again: the row and the button read the same setup.
    #[test]
    fn the_lyrics_button_follows_the_extension_switch() {
        let real = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let mut s = SpicetifySetup::default();
        s.extensions = vec![Extension { file: "popupLyrics.js".into(), path: Some(real), enabled_in_config: true, description: String::new() }];
        let row = rows(&s, &[], &BTreeMap::new()).into_iter().find(|r| r.file == "popupLyrics.js").expect("the row");
        assert_eq!(row.state(), State::On);
        assert!(crate::lyrics::extension_on(&s), "on: the button shows");
        s.extensions[0].enabled_in_config = false;
        let row = rows(&s, &[], &BTreeMap::new()).into_iter().find(|r| r.file == "popupLyrics.js").expect("the row");
        assert_eq!(row.state(), State::Off);
        assert!(!crate::lyrics::extension_on(&s), "off: the button goes");
    }
}
