//! The Spotify settings page: what Spotify itself lets a subscriber set.
//!
//! Tonebox does not keep these values. Spotify does, in its own `prefs` file, and it reads them
//! when it starts. The page therefore edits that file in place: every other line, and the order of
//! the lines, is left alone. Spotify's engine must start again before a change is used.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

use super::*;

/// The five tiers of Spotify's bitrate enumeration, with what each one means.
const QUALITY: &[(u8, &str, &str)] = &[
    (1, "Low", "about 24 kbit/s"),
    (2, "Normal", "about 96 kbit/s"),
    (3, "High", "about 160 kbit/s"),
    (4, "Very high", "about 320 kbit/s"),
    (5, "Lossless", "up to FLAC"),
];

/// How long a crossfade may be, in seconds.
const CROSSFADE_MAX_S: f32 = 12.0;

/// The "clear app data" button waits for a second click within this time; that is kept here.
const CLEAR_CONFIRM: Duration = Duration::from_secs(6);
static CLEAR_ARMED: Mutex<Option<Instant>> = Mutex::new(None);

fn still_armed(armed_at: Option<Instant>, now: Instant) -> bool {
    armed_at.is_some_and(|t| now.duration_since(t) < CLEAR_CONFIRM)
}

/// Leaving the page takes the armed state away, so the next visit starts with one click.
pub(super) fn disarm_clear() {
    *CLEAR_ARMED.lock().unwrap() = None;
}

/// Spotify's own preferences file, as text lines. Only the keys the page owns are changed.
#[derive(Clone, Default, PartialEq, Debug)]
struct Prefs {
    lines: Vec<String>,
}

impl Prefs {
    fn parse(text: &str) -> Self {
        Prefs { lines: text.lines().map(str::to_string).collect() }
    }

    fn get(&self, key: &str) -> Option<String> {
        let head = format!("{key}=");
        self.lines.iter().find_map(|l| l.strip_prefix(&head)).map(|v| v.trim().trim_matches('"').to_string())
    }

    /// The same key with a new value, where it already stood; a missing key goes at the end.
    fn set(&mut self, key: &str, value: &str) {
        let head = format!("{key}=");
        let line = format!("{key}={value}");
        match self.lines.iter().position(|l| l.starts_with(&head)) {
            Some(i) => self.lines[i] = line,
            None => self.lines.push(line),
        }
    }

    fn number(&self, key: &str) -> Option<u8> {
        self.get(key).and_then(|v| v.parse().ok())
    }

    fn flag(&self, key: &str) -> Option<bool> {
        self.get(key).map(|v| v == "true")
    }

    fn text(&self) -> String {
        let mut out = self.lines.join("\n");
        out.push('\n');
        out
    }
}

/// Where Spotify keeps its files: `%APPDATA%\Spotify` on Windows, `~/.config/spotify` on Linux.
fn spotify_dir() -> Option<PathBuf> {
    let base = dirs::config_dir()?;
    ["Spotify", "spotify"].iter().map(|n| base.join(n)).find(|d| d.is_dir())
}

/// The per-account file Spotify writes when a setting is changed by hand. Without an account
/// folder it falls back to the global file.
fn prefs_path() -> Option<PathBuf> {
    let dir = spotify_dir()?;
    let global = dir.join("prefs");
    let user = Prefs::parse(&std::fs::read_to_string(&global).unwrap_or_default()).get("autologin.username").unwrap_or_default();
    let own = dir.join("Users").join(format!("{user}-user")).join("prefs");
    if !user.is_empty() && own.is_file() {
        Some(own)
    } else if global.is_file() {
        Some(global)
    } else {
        None
    }
}

/// The last read of the file, so a page that stays open does not read it on every frame.
static CACHE: Mutex<Option<(PathBuf, Option<SystemTime>, Prefs)>> = Mutex::new(None);

fn prefs() -> Prefs {
    let Some(path) = prefs_path() else { return Prefs::default() };
    let stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    if let Some((cached_path, cached_stamp, cached)) = &*CACHE.lock().unwrap() {
        if cached_path == &path && cached_stamp == &stamp {
            return cached.clone();
        }
    }
    let read = Prefs::parse(&std::fs::read_to_string(&path).unwrap_or_default());
    *CACHE.lock().unwrap() = Some((path, stamp, read.clone()));
    read
}

/// Writes the file through a temporary one beside it, so a crash cannot leave half a file.
fn save_prefs(p: &Prefs) -> Result<(), String> {
    let path = prefs_path().ok_or_else(|| "Spotify's preferences file was not found".to_string())?;
    let tmp = path.with_extension("tonebox-new");
    std::fs::write(&tmp, p.text()).map_err(|e| format!("Could not write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not replace {}: {e}", path.display())
    })?;
    *CACHE.lock().unwrap() = None;
    crate::logger::info(&format!("Spotify settings written to {}", path.display()));
    Ok(())
}

/// Where a setting is kept, for the line under it.
fn where_line() -> String {
    match prefs_path() {
        Some(p) => format!("Kept by Spotify in {}", p.display()),
        None => "Spotify's preferences file was not found on this computer.".to_string(),
    }
}

fn dir_size(dir: &std::path::Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0 };
    rd.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn cache_size() -> u64 {
    dir_size(&crate::datadir::cache_dir())
}

/// Bytes in the words a person reads.
fn size_text(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.1} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} kB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} bytes")
    }
}

/// Removes the cache Tonebox rebuilds by itself: the last session, cover images and lyric times.
/// Settings, `custom.css`, `custom.js`, Spotify's files and Spicetify's files stay.
fn clear_app_data() -> Result<u64, String> {
    let base = crate::datadir::cache_dir();
    let before = cache_size();
    for p in [base.join("session.json"), base.join("covers"), base.join("wordlyrics")] {
        let r = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        if let Err(e) = r {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(format!("Could not remove {}: {e}", p.display()));
            }
        }
    }
    Ok(before)
}

/// Restarts Spotify's engine so it reads the settings again. Its window stays hidden.
fn restart_spotify(app: &mut TonApp) -> bool {
    if crate::datadir::isolated() {
        crate::logger::info("dev mode: Spotify restart skipped");
        return false;
    }
    if app.conn != Conn::Connected || !engine::quit(app.port) {
        return false;
    }
    app.restart_visible = false;
    app.restart_at = Some(Instant::now() + Duration::from_millis(1800));
    crate::logger::info("restarting Spotify for the settings");
    true
}

pub fn page(app: &mut TonApp, ui: &mut Ui) {
    let text = app.c("text");
    let sub = app.c("subtext");
    let card = with_alpha(app.c("main-elevated"), 0.9);
    let chip_bg = with_alpha(app.c("subtext"), 0.14);
    let accent = app.c("accent");
    let error = app.c("notification-error");
    let premium = app.info.as_ref().is_some_and(|i| i.product.eq_ignore_ascii_case("premium"));
    let mut prefs = prefs();
    let mut changed = false;

    app.header_gradient(ui, accent, 240.0);
    egui::ScrollArea::vertical().id_salt("spotify-settings").auto_shrink([false, false]).show(ui, |ui| {
        let pad = content_pad(ui.available_width());
        let inner_w = (ui.available_width() - pad * 2.0).max(320.0);
        ui.add_space(28.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Spotify settings").font(bold(46.0)).color(text));
                let who = app.info.as_ref().map(|i| format!("{} · {} plan", i.user, i.product)).unwrap_or_else(|| "Not connected to Spotify".to_string());
                ui.label(egui::RichText::new(who).font(regular(14.0)).color(text));
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            let found = prefs_path().is_some();
            let line = if found {
                "Spotify reads these when it starts. Tonebox writes them into Spotify's own preferences file; the values are Spotify's, not Tonebox's.".to_string()
            } else {
                "Tonebox could not find Spotify's preferences file on this computer.".to_string()
            };
            ui.label(egui::RichText::new(line).font(regular(13.0)).color(if found { sub } else { error }));
        });
        ui.add_space(24.0);

        // ---------------------------------------------------------------- streaming quality
        section(ui, pad, "Streaming quality", "How much data Spotify uses for the music it plays right now.", text, sub);
        quality_row(&mut prefs, ui, pad, inner_w, card, chip_bg, text, sub, accent, premium, "audio.play_bitrate_enumeration", "Streaming", &mut changed);
        ui.add_space(16.0);

        // ---------------------------------------------------------------- download quality
        section(ui, pad, "Download quality", "The quality of the songs kept on disk for listening offline.", text, sub);
        quality_row(&mut prefs, ui, pad, inner_w, card, chip_bg, text, sub, accent, premium, "audio.sync_bitrate_enumeration", "Downloads", &mut changed);
        ui.add_space(16.0);

        // ---------------------------------------------------------------- normalisation
        section(ui, pad, "Volume normalisation", "Plays every song at about the same loudness, so a quiet track is not lost after a loud one.", text, sub);
        frame_row(ui, pad, inner_w, card, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Same loudness for every song").font(bold(16.0)).color(text));
                    ui.label(egui::RichText::new(format!("{} · key audio.normalize_v2", where_line())).font(regular(12.0)).color(sub));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let on = prefs.flag("audio.normalize_v2").unwrap_or(false);
                    if let Some(next) = switch(ui, on, true, accent, sub, "Turn on in Spotify's preferences file", "Turn off in Spotify's preferences file") {
                        prefs.set("audio.normalize_v2", if next { "true" } else { "false" });
                        changed = true;
                    }
                });
            });
        });
        ui.add_space(16.0);

        // ---------------------------------------------------------------- crossfade
        section(ui, pad, "Crossfade", "Blends the end of one song into the start of the next.", text, sub);
        let fade_on = prefs.flag("audio.crossfade_v2").unwrap_or(false);
        let fade_s = prefs.get("audio.crossfade.time_v2").and_then(|v| v.parse::<u32>().ok()).map(|ms| (ms as f32 / 1000.0).min(CROSSFADE_MAX_S)).unwrap_or(0.0);
        frame_row(ui, pad, inner_w, card, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(if fade_on { format!("Crossfade {:.0} s", fade_s.max(1.0)) } else { "Crossfade is off".to_string() }).font(bold(16.0)).color(text));
                    ui.label(egui::RichText::new(format!("{} · keys audio.crossfade_v2, audio.crossfade.time_v2", where_line())).font(regular(12.0)).color(sub));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(next) = switch(ui, fade_on, true, accent, sub, "Turn on in Spotify's preferences file", "Turn off in Spotify's preferences file") {
                        prefs.set("audio.crossfade_v2", if next { "true" } else { "false" });
                        if next {
                            prefs.set("audio.crossfade.time_v2", &format!("{}", (fade_s.max(1.0) * 1000.0) as u32));
                        }
                        changed = true;
                    }
                });
            });
            if fade_on {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let (_, moved) = slider_bar(ui, (inner_w - 140.0).max(120.0), fade_s / CROSSFADE_MAX_S, with_alpha(sub, 0.25), sub, accent, accent, true);
                    if let Some(f) = moved {
                        let secs = (f * CROSSFADE_MAX_S).round().clamp(1.0, CROSSFADE_MAX_S);
                        let ms = (secs * 1000.0) as u32;
                        // Only a new whole second is a change: a drag must not rewrite the file on every frame.
                        if prefs.get("audio.crossfade.time_v2").and_then(|v| v.parse::<u32>().ok()) != Some(ms) {
                            prefs.set("audio.crossfade.time_v2", &format!("{ms}"));
                            changed = true;
                        }
                    }
                    ui.label(egui::RichText::new(format!("{:.0} s", fade_s.max(1.0))).font(regular(13.0)).color(sub));
                });
            }
        });
        ui.add_space(16.0);

        // ---------------------------------------------------------------- autoplay
        section(ui, pad, "Autoplay", "Keeps playing similar songs when an album or a playlist ends.", text, sub);
        frame_row(ui, pad, inner_w, card, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Keep the music going").font(bold(16.0)).color(text));
                    ui.label(
                        egui::RichText::new("Spotify keeps this on your account since 2023, not on this computer, so Tonebox cannot read or change it. Change it in Spotify's own settings on any device and it applies here too.")
                            .font(regular(12.0))
                            .color(sub),
                    );
                });
            });
        });
        ui.add_space(16.0);

        // ---------------------------------------------------------------- equaliser
        section(ui, pad, "Equaliser", "The six bands Spotify keeps for its own equaliser, with presets Tonebox adds.", text, sub);
        frame_row(ui, pad, inner_w, card, |ui| {
            super::equalizer::section(app, ui);
        });
        ui.add_space(24.0);

        // ---------------------------------------------------------------- app data
        section(ui, pad, "App data", "The cache Tonebox rebuilds by itself. Your settings and your own CSS and script are not touched.", text, sub);
        let size = cache_size();
        frame_row(ui, pad, inner_w, card, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Clear Tonebox app data").font(bold(16.0)).color(text));
                    let note = format!(
                        "Removes the saved library and player state, the cover images and the lyric times ({}) from {}. Keeps settings.json, custom.css, custom.js, Spotify's files and Spicetify's files. Tonebox fills the cache again while it plays.",
                        size_text(size),
                        crate::datadir::cache_dir().display()
                    );
                    ui.add(egui::Label::new(egui::RichText::new(note).font(regular(12.0)).color(sub)).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let now = Instant::now();
                    let armed = still_armed(*CLEAR_ARMED.lock().unwrap(), now);
                    let label = if armed { "Click again to clear" } else { "Clear app data" };
                    let resp = if armed {
                        pill(ui, label, error, on(error), None)
                    } else {
                        pill(ui, label, Color32::TRANSPARENT, text, Some(sub))
                    };
                    if resp.clicked() {
                        if armed {
                            *CLEAR_ARMED.lock().unwrap() = None;
                            match clear_app_data() {
                                Ok(before) => app.notify(format!("Cleared {} of app data. Tonebox keeps playing and fills it again.", size_text(before))),
                                Err(e) => app.notify(e),
                            }
                        } else {
                            *CLEAR_ARMED.lock().unwrap() = Some(now);
                        }
                    }
                });
            });
        });
        ui.add_space(16.0);

        if changed {
            if let Err(e) = save_prefs(&prefs) {
                app.notify(e);
            }
        }

        // ---------------------------------------------------------------- restart
        ui.horizontal(|ui| {
            ui.add_space(pad);
            if pill(ui, "Restart Spotify", app.c("button"), on(app.c("button")), None)
                .on_hover_text("Spotify reads these settings when it starts. Tonebox reopens its engine and keeps its window hidden.")
                .clicked()
            {
                if restart_spotify(app) {
                    app.notify("Restarting Spotify to use the new settings…");
                } else {
                    app.notify("Spotify is not connected, so it was not restarted. Close and reopen Spotify yourself.");
                }
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Every change is saved at once; Spotify uses it after a restart.").font(regular(13.0)).color(sub));
        });
        ui.add_space(40.0);
    });
}

/// A rounded card with the page's padding, the shape every setting sits in.
fn frame_row(ui: &mut Ui, pad: f32, inner_w: f32, card: Color32, add: impl FnOnce(&mut Ui)) {
    Frame::NONE.inner_margin(Margin { left: pad as i8, right: 0, top: 0, bottom: 0 }).show(ui, |ui| {
        Frame::new().fill(card).corner_radius(10).inner_margin(Margin::symmetric(18, 16)).show(ui, |ui| {
            ui.set_width((inner_w - 36.0).max(200.0));
            add(ui);
        });
    });
}

/// Five chips for one bitrate enumeration, plus the line that says what it costs.
#[allow(clippy::too_many_arguments)]
fn quality_row(prefs: &mut Prefs, ui: &mut Ui, pad: f32, inner_w: f32, card: Color32, chip_bg: Color32, text: Color32, sub: Color32, accent: Color32, premium: bool, key: &str, what: &str, changed: &mut bool) {
    let now = prefs.number(key).unwrap_or(3);
    frame_row(ui, pad, inner_w, card, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (value, name, detail) in QUALITY {
                let needs_premium = *value >= 4;
                let usable = premium || !needs_premium;
                let selected = now == *value;
                let fg = if usable { text } else { with_alpha(sub, 0.6) };
                let resp = chip(ui, name, selected, chip_bg, accent, fg);
                let resp = if usable { resp.on_hover_text(format!("{what} at {detail}")) } else { resp.on_hover_text("This needs Spotify Premium") };
                if resp.clicked() && usable && !selected {
                    prefs.set(key, &value.to_string());
                    if key == "audio.play_bitrate_enumeration" {
                        // Spotify reads both the metered and the non-metered key; keep them in step.
                        prefs.set("audio.play_bitrate_non_metered_enumeration", &value.to_string());
                        prefs.set("audio.play_bitrate_non_metered_migrated", "true");
                    }
                    *changed = true;
                }
            }
        });
        ui.add_space(8.0);
        let note = if premium {
            "Higher quality uses more data. Very high and Lossless also need a fast connection."
        } else {
            "Higher quality uses more data. Very high and Lossless need Spotify Premium."
        };
        ui.label(egui::RichText::new(note).font(regular(12.0)).color(sub));
        let found = prefs_path().is_some();
        ui.label(egui::RichText::new(if found { format!("{} · key {key}", where_line()) } else { where_line() }).font(regular(12.0)).color(sub));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "app.last-launched-version=\"1.3\"\naudio.normalize_v2=false\nautologin.username=\"abc123\"\naudio.play_bitrate_enumeration=2\n";

    #[test]
    fn a_change_keeps_every_other_line_and_its_order() {
        let mut p = Prefs::parse(SAMPLE);
        p.set("audio.normalize_v2", "true");
        assert_eq!(p.text(), "app.last-launched-version=\"1.3\"\naudio.normalize_v2=true\nautologin.username=\"abc123\"\naudio.play_bitrate_enumeration=2\n");
    }

    #[test]
    fn a_missing_key_is_added_at_the_end() {
        let mut p = Prefs::parse(SAMPLE);
        p.set("audio.crossfade_v2", "true");
        assert_eq!(p.text().lines().last(), Some("audio.crossfade_v2=true"));
        assert_eq!(p.text().lines().count(), 5);
    }

    #[test]
    fn a_key_is_not_duplicated_when_it_is_set_twice() {
        let mut p = Prefs::parse(SAMPLE);
        p.set("audio.play_bitrate_enumeration", "4");
        p.set("audio.play_bitrate_enumeration", "5");
        assert_eq!(p.text().matches("audio.play_bitrate_enumeration=").count(), 1);
        assert_eq!(p.number("audio.play_bitrate_enumeration"), Some(5));
    }

    #[test]
    fn values_round_trip_and_quotes_come_off() {
        let mut p = Prefs::parse(SAMPLE);
        p.set("audio.crossfade.time_v2", "4000");
        let back = Prefs::parse(&p.text());
        assert_eq!(back.get("audio.crossfade.time_v2").as_deref(), Some("4000"));
        assert_eq!(back.get("autologin.username").as_deref(), Some("abc123"));
        assert_eq!(back.flag("audio.normalize_v2"), Some(false));
    }

    #[test]
    fn an_empty_file_is_valid() {
        let p = Prefs::parse("");
        assert!(p.get("audio.normalize_v2").is_none());
        assert_eq!(p.text(), "\n");
    }

    #[test]
    fn the_clear_button_disarms_after_a_while() {
        let now = Instant::now();
        assert!(!still_armed(None, now));
        assert!(still_armed(Some(now), now));
        assert!(still_armed(Some(now - CLEAR_CONFIRM + Duration::from_millis(1)), now));
        assert!(!still_armed(Some(now - CLEAR_CONFIRM), now));
    }
}
