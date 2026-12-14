//! The equaliser: Spotify's six bands, presets, and where the values are kept.
//!
//! Spotify's desktop client keeps its equaliser in the per-account `prefs` file as plain
//! `key=value` lines. The band gains are fixed point: `round(dB / 12 * INT32_MAX)`, so
//! `2147483647` is +12 dB, `0` is flat and `-2147483647` is -12 dB. Tonebox reads those keys,
//! draws them, and writes them back; Spotify reads the file when it starts, so the section offers
//! a restart of the engine after a change.
//!
//! The person's own presets are Tonebox's, not Spotify's: they live in `equalizer.json` in
//! Tonebox's settings folder, because Spotify's prefs only know the six gains.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use crate::ui_kit::{bold, on, pill, regular, with_alpha};

use super::TonApp;

/// Spotify's six bands: the frequency, the name it goes by, and the prefs key it uses.
const BANDS: &[(&str, &str, &str)] = &[
    ("60 Hz", "Low shelf", "audio.equalizer.low_shelf_gain_v2"),
    ("150 Hz", "Low peak", "audio.equalizer.low_peak_gain_v2"),
    ("400 Hz", "Low mid", "audio.equalizer.low_mid_peak_gain_v2"),
    ("1 kHz", "High mid", "audio.equalizer.high_mid_peak_gain_v2"),
    ("2.4 kHz", "High peak", "audio.equalizer.high_peak_gain_v2"),
    ("15 kHz", "High shelf", "audio.equalizer.high_shelf_gain_v2"),
];

/// Spotify stores a gain as a whole number from -INT32_MAX (-12 dB) to INT32_MAX (+12 dB).
const GAIN_MAX: f64 = 2147483647.0;

/// Presets that always exist, along the curves Spotify ships (dB per band, 60 Hz to 15 kHz).
const PRESETS: &[(&str, [f64; 6])] = &[
    ("Flat", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Bass boost", [4.25, 3.5, 1.25, 0.0, 0.0, 0.0]),
    ("Vocal", [0.0, 0.0, 3.0, 1.5, 3.5, 0.0]),
    ("Rock", [4.0, 3.0, -0.5, -1.0, 0.5, 4.5]),
    ("Podcast", [3.0, 1.5, 0.0, -0.5, 1.0, 2.0]),
    ("Dance", [6.55, 4.99, 1.92, 3.65, 5.15, 0.0]),
];

/// The six gains and the switch, as Spotify has them on disk.
#[derive(Clone, Copy, PartialEq)]
struct Bands {
    on: bool,
    gains: [f64; 6],
}

impl Default for Bands {
    fn default() -> Self {
        Bands {
            on: false,
            gains: [0.0; 6],
        }
    }
}

/// What the section remembers between frames: the file it read, and the name being typed.
#[derive(Default)]
struct State {
    path: Option<PathBuf>,
    stamp: Option<SystemTime>,
    bands: Bands,
    /// The file could not be read or written; shown under the bands.
    problem: Option<String>,
    /// Something was written that Spotify has not read yet.
    written: bool,
    preset_name: String,
    notice: Option<String>,
}

static PANEL: Mutex<Option<State>> = Mutex::new(None);

/// A preset the person saved, in `equalizer.json`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Preset {
    name: String,
    /// dB per band, 60 Hz to 15 kHz.
    gains: Vec<f64>,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct PresetFile {
    #[serde(default)]
    presets: Vec<Preset>,
}

fn dir() -> PathBuf {
    dirs::config_dir().unwrap_or_default().join("tonebox")
}

fn preset_path() -> PathBuf {
    dir().join("equalizer.json")
}

fn read_presets() -> Vec<Preset> {
    std::fs::read_to_string(preset_path())
        .ok()
        .and_then(|t| serde_json::from_str::<PresetFile>(&t).ok())
        .map(|f| f.presets)
        .unwrap_or_default()
}

fn write_presets(presets: &[Preset]) -> Result<(), String> {
    let p = preset_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Couldn't make {}: {e}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(&PresetFile {
        presets: presets.to_vec(),
    })
    .map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(|e| format!("Couldn't write {}: {e}", p.display()))
}

/// Spotify's settings folders, whichever way this system spells them (Windows "Spotify",
/// Linux "spotify").
fn spotify_dirs() -> Vec<PathBuf> {
    let Some(cfg) = dirs::config_dir() else {
        return Vec::new();
    };
    ["Spotify", "spotify"]
        .iter()
        .map(|n| cfg.join(n))
        .filter(|p| p.is_dir())
        .collect()
}

/// The account stored in the global prefs: `autologin.username="…"`.
fn account(base: &Path) -> Option<String> {
    let text = std::fs::read_to_string(base.join("prefs")).ok()?;
    text.lines().find_map(|l| {
        let v = l
            .strip_prefix("autologin.username=")?
            .trim()
            .trim_matches('"');
        (!v.is_empty()).then(|| v.to_string())
    })
}

/// The prefs file Spotify reads: the per-account one when it is there, else the global one.
fn prefs_path() -> Option<PathBuf> {
    for base in spotify_dirs() {
        if let Some(user) = account(&base) {
            let p = base
                .join("Users")
                .join(format!("{user}-user"))
                .join("prefs");
            if p.is_file() {
                return Some(p);
            }
        }
        let global = base.join("prefs");
        if global.is_file() {
            return Some(global);
        }
    }
    None
}

fn encode(db: f64) -> i64 {
    (db.clamp(-12.0, 12.0) / 12.0 * GAIN_MAX).round() as i64
}

fn decode(raw: i64) -> f64 {
    (raw as f64 / GAIN_MAX * 12.0).clamp(-12.0, 12.0)
}

/// The value of `key` in a prefs file.
fn value_of(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        l.strip_prefix(key)?
            .strip_prefix('=')
            .map(|v| v.trim().to_string())
    })
}

fn read_bands(path: &Path) -> Result<Bands, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let mut b = Bands {
        on: value_of(&text, "audio.equalizer_v2").as_deref() == Some("true"),
        gains: [0.0; 6],
    };
    for (i, (_, _, key)) in BANDS.iter().enumerate() {
        if let Some(raw) = value_of(&text, key).and_then(|v| v.parse::<i64>().ok()) {
            b.gains[i] = decode(raw);
        }
    }
    Ok(b)
}

/// Writes `pairs` into a prefs file: a key that is there is replaced in place (so the file keeps
/// its order and every other line), a key that is not is added at the end.
fn write_keys(path: &Path, pairs: &[(&str, String)]) -> Result<(), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for (key, value) in pairs {
        let head = format!("{key}=");
        match lines.iter_mut().find(|l| l.starts_with(&head)) {
            Some(line) => *line = format!("{key}={value}"),
            None => lines.push(format!("{key}={value}")),
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    let tmp = path.with_extension("new");
    std::fs::write(&tmp, out).map_err(|e| format!("Couldn't write {}: {e}", tmp.display()))?;
    // Spotify may hold the file for a moment; try again before giving up.
    let start = std::time::Instant::now();
    loop {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) if start.elapsed().as_secs() > 3 => {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("Couldn't replace {}: {e}", path.display()));
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(200)),
        }
    }
}

fn save(path: &Path, bands: Bands) -> Result<(), String> {
    let mut pairs: Vec<(&str, String)> = vec![("audio.equalizer_v2", bands.on.to_string())];
    for (i, (_, _, key)) in BANDS.iter().enumerate() {
        pairs.push((key, encode(bands.gains[i]).to_string()));
    }
    write_keys(path, &pairs)
}

/// Runs `f` on the state, reading the prefs file again when it changed on disk.
fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = PANEL.lock().unwrap();
    let state = guard.get_or_insert_with(Default::default);
    let path = prefs_path();
    let stamp = path
        .as_ref()
        .and_then(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    if state.path != path || (state.stamp != stamp && !state.written) {
        state.path = path.clone();
        state.stamp = stamp;
        match &path {
            Some(p) => match read_bands(p) {
                Ok(b) => {
                    state.bands = b;
                    state.problem = None;
                }
                Err(e) => state.problem = Some(e),
            },
            None => {
                state.problem = Some(
                    "Spotify's prefs file was not found, so the equaliser cannot be saved.".into(),
                )
            }
        }
    }
    f(state)
}

/// The equaliser section: the switch, the six bands, presets and where each value is kept.
pub fn section(app: &mut TonApp, ui: &mut egui::Ui) {
    let text = app.c("text");
    let sub = app.c("subtext");
    let accent = app.c("accent");
    let track = app.c("main-elevated");
    let card = with_alpha(app.c("main-elevated"), 0.85);
    let danger = app.c("notification-error");

    let mut restart = false;
    with_state(|state| {
        let mut changed = false;
        egui::Frame::new().fill(card).corner_radius(10).inner_margin(egui::Margin::symmetric(18, 16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Equaliser").font(bold(17.0)).color(text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(v) = our_switch(ui, state.bands.on, accent, sub) {
                        state.bands.on = v;
                        changed = true;
                    }
                    ui.label(egui::RichText::new(if state.bands.on { "On" } else { "Off" }).font(regular(13.0)).color(sub));
                });
            });
            ui.label(
                egui::RichText::new("Six bands, filtered by Spotify's own engine. A switch or a band is saved in Spotify's prefs file the moment you change it; Spotify reads that file when it starts.")
                    .font(regular(12.0))
                    .color(with_alpha(sub, 0.85)),
            );
            ui.add_space(10.0);

            ui.add_enabled_ui(state.bands.on, |ui| {
                for (i, (hz, kind, _)) in BANDS.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.allocate_ui(vec2(132.0, 26.0), |ui| {
                            ui.label(egui::RichText::new(*kind).font(regular(13.0)).color(text));
                        });
                        ui.allocate_ui(vec2(58.0, 26.0), |ui| {
                            ui.label(egui::RichText::new(*hz).font(regular(12.0)).color(with_alpha(sub, 0.9)));
                        });
                        let mut db = state.bands.gains[i];
                        if band_slider(ui, &mut db, accent, track, sub) {
                            state.bands.gains[i] = db;
                            changed = true;
                        }
                        ui.allocate_ui(vec2(64.0, 26.0), |ui| {
                            let v = state.bands.gains[i];
                            let label = if v.abs() < 0.05 { "0.0 dB".to_string() } else { format!("{v:+.1} dB") };
                            ui.label(egui::RichText::new(label).font(regular(12.0)).color(if v.abs() < 0.05 { sub } else { text }));
                        });
                    });
                }
            });

            // Presets: the six that always exist, then the person's own.
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let mut apply: Option<[f64; 6]> = None;
                for (name, gains) in PRESETS {
                    let active = (0..6).all(|i| (state.bands.gains[i] - gains[i]).abs() < 0.05);
                    if chip(ui, name, active, accent, sub, text) {
                        apply = Some(*gains);
                    }
                }
                if let Some(g) = apply {
                    state.bands.gains = g;
                    state.bands.on = true;
                    changed = true;
                }
            });

            let presets = read_presets();
            if !presets.is_empty() {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let mut apply: Option<[f64; 6]> = None;
                    let mut remove: Option<String> = None;
                    for p in &presets {
                        if chip(ui, &p.name, false, accent, sub, text) {
                            let mut g = [0.0; 6];
                            for (i, v) in p.gains.iter().take(6).enumerate() {
                                g[i] = *v;
                            }
                            apply = Some(g);
                        }
                        if ui.small_button("×").on_hover_text(format!("Delete {}", p.name)).clicked() {
                            remove = Some(p.name.clone());
                        }
                    }
                    if let Some(g) = apply {
                        state.bands.gains = g;
                        state.bands.on = true;
                        changed = true;
                    }
                    if let Some(name) = remove {
                        let rest: Vec<Preset> = presets.iter().filter(|p| p.name != name).cloned().collect();
                        state.notice = Some(match write_presets(&rest) {
                            Ok(()) => format!("{name} deleted"),
                            Err(e) => e,
                        });
                    }
                });
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Save the current bands as").font(regular(12.0)).color(sub));
                let w = (ui.available_width() - 190.0).clamp(120.0, 220.0);
                ui.add(
                    egui::TextEdit::singleline(&mut state.preset_name)
                        .hint_text(egui::RichText::new("a name").color(with_alpha(sub, 0.7)))
                        .desired_width(w)
                        .font(regular(13.0))
                        .text_color(text),
                );
                let name = state.preset_name.trim().to_string();
                if pill(ui, "Save preset", app.c("button"), on(app.c("button")), None).clicked() && !name.is_empty() {
                    let mut all = read_presets();
                    all.retain(|p| p.name != name);
                    all.push(Preset { name: name.clone(), gains: state.bands.gains.to_vec() });
                    state.notice = Some(match write_presets(&all) {
                        Ok(()) => {
                            state.preset_name.clear();
                            format!("{name} saved")
                        }
                        Err(e) => e,
                    });
                }
            });
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Your own presets are saved in equalizer.json in Tonebox's settings folder. Spotify does not know them; they only fill the bands.").font(regular(11.5)).color(with_alpha(sub, 0.8)));

            if let Some(p) = &state.problem {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(p).font(regular(12.0)).color(danger));
            }
            if let Some(n) = &state.notice {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(n).font(regular(12.0)).color(sub));
            }
            if state.written {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if pill(ui, "Restart Spotify to hear it", app.c("button"), on(app.c("button")), None).clicked() {
                        restart = true;
                    }
                    ui.label(egui::RichText::new("Spotify reads the equaliser only when it starts.").font(regular(12.0)).color(sub));
                });
            }
        });
        if changed {
            if let Some(path) = state.path.clone() {
                match save(&path, state.bands) {
                    Ok(()) => {
                        state.written = true;
                        state.problem = None;
                        state.stamp = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                    }
                    Err(e) => state.problem = Some(e),
                }
            } else {
                state.problem = Some(
                    "Spotify's prefs file was not found, so the equaliser cannot be saved.".into(),
                );
            }
        }
    });
    if restart {
        app.restart_as_engine();
    }
}

/// A thin slider from -12 to +12 dB: the track in `main-elevated`, the filled part in `accent`.
/// Returns true when the person moved it.
fn band_slider(
    ui: &mut egui::Ui,
    db: &mut f64,
    accent: Color32,
    track: Color32,
    sub: Color32,
) -> bool {
    let w = (ui.available_width() - 80.0).clamp(120.0, 460.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click_and_drag());
    let mid = rect.center().y;
    let line = Rect::from_min_max(pos2(rect.left(), mid - 2.0), pos2(rect.right(), mid + 2.0));
    let p = ui.painter();
    p.rect_filled(line, 2.0, track);
    let zero = rect.left() + rect.width() / 2.0;
    let x_for = |v: f64| rect.left() + (((v + 12.0) / 24.0) as f32) * rect.width();
    let x = x_for(*db);
    let (left, right) = if x >= zero { (zero, x) } else { (x, zero) };
    p.rect_filled(
        Rect::from_min_max(pos2(left, mid - 2.0), pos2(right, mid + 2.0)),
        2.0,
        accent,
    );
    p.line_segment(
        [pos2(zero, mid - 7.0), pos2(zero, mid + 7.0)],
        Stroke::new(1.0, with_alpha(sub, 0.5)),
    );
    let hovered = resp.hovered() || resp.dragged();
    p.circle_filled(pos2(x, mid), if hovered { 7.0 } else { 6.0 }, accent);
    p.circle_filled(pos2(x, mid), 2.0, on(accent));
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
            // Half a dB per step, the way a person sets it.
            let v = ((t * 24.0 - 12.0) * 2.0).round() / 2.0;
            if (v - *db).abs() > f64::EPSILON {
                *db = v;
                return true;
            }
        }
    }
    false
}

/// A small on/off switch in Tonebox's style, with its own hover text.
fn our_switch(ui: &mut egui::Ui, is_on: bool, accent: Color32, sub: Color32) -> Option<bool> {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(
        rect,
        10.0,
        if is_on { accent } else { with_alpha(sub, 0.35) },
    );
    let knob = if is_on {
        rect.right() - 10.0
    } else {
        rect.left() + 10.0
    };
    p.circle_filled(
        pos2(knob, rect.center().y),
        7.0,
        if is_on { on(accent) } else { Color32::WHITE },
    );
        let resp = resp.on_hover_text(if is_on { "Turn the equaliser off" } else { "Turn the equaliser on" });
    if resp.clicked() { Some(!is_on) } else { None }
}

/// A preset chip: the picked one is filled with the accent colour.
fn chip(
    ui: &mut egui::Ui,
    label: &str,
    active: bool,
    accent: Color32,
    sub: Color32,
    text: Color32,
) -> bool {
    let g = ui
        .painter()
        .layout_no_wrap(label.to_string(), regular(12.0), text);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 22.0, 26.0), Sense::click());
    let p = ui.painter();
    if active {
        p.rect_filled(rect, 13.0, accent);
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            regular(12.0),
            on(accent),
        );
    } else {
        p.rect_filled(
            rect,
            13.0,
            with_alpha(sub, if resp.hovered() { 0.22 } else { 0.12 }),
        );
        p.rect_stroke(
            rect,
            13.0,
            Stroke::new(1.0, with_alpha(sub, 0.45)),
            StrokeKind::Inside,
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            regular(12.0),
            text,
        );
    }
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gain_survives_the_round_trip() {
        for db in [-12.0, -7.5, -3.0, -0.5, 0.0, 2.5, 6.0, 12.0] {
            let back = decode(encode(db));
            assert!((back - db).abs() < 0.01, "{db} dB came back as {back}");
        }
        assert_eq!(encode(12.0), 2147483647);
        assert_eq!(encode(0.0), 0);
        assert_eq!(encode(-12.0), -2147483647);
    }

    #[test]
    fn the_prefs_file_keeps_every_other_line_in_order() {
        let dir = std::env::temp_dir().join(format!("tonebox-eq-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prefs");
        std::fs::write(&path, "connect.mdns_devices=\"[]\"\naudio.equalizer.low_peak_gain_v2=123\nautologin.username=\"someone\"\n").unwrap();
        write_keys(
            &path,
            &[
                ("audio.equalizer.low_peak_gain_v2", "456".into()),
                ("audio.equalizer_v2", "true".into()),
            ],
        )
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text,
            "connect.mdns_devices=\"[]\"\naudio.equalizer.low_peak_gain_v2=456\nautologin.username=\"someone\"\naudio.equalizer_v2=true\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_bands_are_read_back_as_they_were_written() {
        let dir = std::env::temp_dir().join(format!("tonebox-eq-bands-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("prefs");
        std::fs::write(&path, "").unwrap();
        let bands = Bands {
            on: true,
            gains: [6.0, 3.0, 0.0, -2.5, 1.0, -12.0],
        };
        save(&path, bands).unwrap();
        let back = read_bands(&path).unwrap();
        assert!(back.on);
        for i in 0..6 {
            assert!((back.gains[i] - bands.gains[i]).abs() < 0.01, "band {i}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_preset_file_reads_what_it_writes() {
        let dir = std::env::temp_dir().join(format!("tonebox-eq-presets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("equalizer.json");
        let f = PresetFile {
            presets: vec![Preset {
                name: "Mine".into(),
                gains: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
            }],
        };
        std::fs::write(&path, serde_json::to_string_pretty(&f).unwrap()).unwrap();
        let back: PresetFile =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back.presets.len(), 1);
        assert_eq!(back.presets[0].name, "Mine");
        assert_eq!(back.presets[0].gains[5], 6.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_key_reads_as_none() {
        assert_eq!(value_of("a=1\nb=2\n", "c"), None);
        assert_eq!(value_of("a=1\nb=2\n", "b"), Some("2".into()));
        assert_eq!(
            value_of("audio.equalizer_v2=true\n", "audio.equalizer_v2"),
            Some("true".into())
        );
    }
}
