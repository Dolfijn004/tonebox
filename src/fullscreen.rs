//! Full App Display: Tonebox's own extension that shows the song that plays on a screen-filling
//! view, with the cover large, the title and the artist, the progress line, the buttons and the
//! times. The row on the Extensions page switches it, and the button in the player bar follows that
//! switch at once (see extensions.rs and app.rs).
//!
//! The extension's file is `extensions/fullAppDisplay.js`, which Tonebox carries and writes itself.
//! The rules here are plain values, so they can be tested without Spotify running.

use eframe::egui::{self, Align2, Color32, Rect, Sense, Stroke, Vec2, pos2, vec2};

use crate::bridge::PlayerState;
use crate::icons::{self, Icon};
use crate::images::Images;
use crate::spicetify::{Palette, SpicetifySetup};
use crate::ui_kit::{bold, cover, fmt_ms, mix, on, regular, text_clip, with_alpha};

/// The file Spicetify loads for this extension.
pub const FILE: &str = "fullAppDisplay.js";

/// True when the extension is on: Spicetify's config lists it and its file is really on disk. A name
/// in the config alone is not enough, the same rule as for the lyrics extension.
pub fn extension_on(setup: &SpicetifySetup) -> bool {
    setup.extensions.iter().any(|e| e.file == FILE && e.enabled_in_config && e.path.as_ref().is_some_and(|p| p.exists()))
}

/// The button in the player bar exists only while the extension is on.
pub fn icon_visible(setup: &SpicetifySetup) -> bool {
    extension_on(setup)
}

/// The view stays open only while the extension is on: switching it off closes it at once.
pub fn view_open(open: bool, extension_on: bool) -> bool {
    open && extension_on
}

/// What the person asked for in the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Toggle,
    Next,
    Prev,
    Heart,
    /// Go to this share of the song (0 to 1).
    Seek(f64),
    Close,
}

/// Where everything sits in a window of this size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub cover: Rect,
    /// The width the title, the artist and the progress line may use.
    pub text_w: f32,
    pub title_y: f32,
    pub artist_y: f32,
    /// The hit area of the progress line.
    pub bar: Rect,
    pub times_y: f32,
    /// Back, play or pause, forward, heart.
    pub buttons: [Rect; 4],
    pub close: Rect,
}

/// The layout for a window of this size: one stack, centred, with the cover on top.
pub fn layout(rect: Rect) -> Layout {
    let pad = 24.0;
    let side = (rect.height() * 0.46).min(rect.width() * 0.42).clamp(96.0, 520.0);
    let text_w = (rect.width() * 0.7).clamp(200.0, 760.0);
    // Cover, title, artist, progress line, times, buttons.
    let stack = side + 30.0 + 30.0 + 34.0 + 22.0 + 34.0 + 28.0;
    let top = rect.top() + ((rect.height() - stack) / 2.0).max(pad);
    let cx = rect.center().x;
    let cover = Rect::from_center_size(pos2(cx, top + side / 2.0), Vec2::splat(side));
    let title_y = cover.bottom() + 30.0;
    let artist_y = title_y + 30.0;
    let bar_y = artist_y + 34.0;
    let times_y = bar_y + 22.0;
    let buttons_y = times_y + 34.0;
    let bar = Rect::from_center_size(pos2(cx, bar_y), vec2(text_w, 16.0));
    let sizes = [36.0, 56.0, 36.0, 32.0];
    let gap = 18.0;
    // Anchor the play button on the centre, so it sits exactly over the progress line.
    let mut x = cx - sizes[0] - gap - sizes[1] / 2.0;
    let mut buttons = [Rect::NOTHING; 4];
    for (i, s) in sizes.iter().enumerate() {
        buttons[i] = Rect::from_center_size(pos2(x + s / 2.0, buttons_y), Vec2::splat(*s));
        x += s + gap;
    }
    let close = Rect::from_center_size(pos2(rect.right() - pad - 16.0, rect.top() + pad + 16.0), Vec2::splat(32.0));
    Layout { cover, text_w, title_y, artist_y, bar, times_y, buttons, close }
}

// ---------------------------------------------------------------- the moving backdrop

/// How light a cover colour may be once it is a wash on the backdrop. The title, the artist and
/// the times stay above 4.5:1 at every point, at every moment, because of this cap.
pub const MAX_WASH_LUM: f32 = 0.30;

/// How strong each of the three washes is at its centre. Slow and soft: a new colour never jumps.
const WASH_ALPHA: [f32; 3] = [0.52, 0.44, 0.36];

/// The text sits on a soft dark plate, and the close button on its own dark disc, so the cover's
/// colours can be strong without ever making a word hard to read.
pub const PLATE_ALPHA: f32 = 0.45;
pub const CLOSE_ALPHA: f32 = 0.35;

/// Where each wash sits and how long its loop takes, in seconds: 47, 63 and 79, so the pattern
/// never repeats quickly and the movement is easy on the eye.
const DRIFT: [(f32, f32, f32); 3] = [(0.30, 0.42, 47.0), (0.72, 0.30, 63.0), (0.52, 0.78, 79.0)];

/// How often the view redraws while it is open: 15 frames a second. The washes loop for a minute,
/// so this looks smooth, and it cost 8 points of one core less than 25 frames a second (measured).
pub const REPAINT_MS: u64 = 66;

/// The relative luminance of a colour, as WCAG defines it (0 is black, 1 is white).
pub fn luminance(c: Color32) -> f32 {
    fn ch(v: u8) -> f32 {
        let s = v as f32 / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    }
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// The contrast ratio of two colours, 1 (the same) to 21 (black on white).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn scaled(c: Color32, f: f32) -> Color32 {
    Color32::from_rgb((c.r() as f32 * f) as u8, (c.g() as f32 * f) as u8, (c.b() as f32 * f) as u8)
}

/// A cover colour taken down to the light the backdrop may give, keeping its hue.
pub fn dim(c: Color32) -> Color32 {
    let mut f = 1.0f32;
    while f > 0.02 && luminance(scaled(c, f)) > MAX_WASH_LUM {
        f -= 0.02;
    }
    scaled(c, f)
}

/// Text that stays readable on the dark backdrop: the theme's colour, pulled towards white.
pub fn on_dark(c: Color32) -> Color32 {
    mix(c, Color32::WHITE, 0.85)
}

/// A colour that has to show on the backdrop (the progress line, the heart): pulled towards white
/// until it is clearly apart from it.
pub fn visible(c: Color32, base: Color32) -> Color32 {
    let mut out = c;
    for _ in 0..24 {
        if contrast(out, base) >= 3.0 {
            return out;
        }
        out = mix(out, Color32::WHITE, 0.08);
    }
    out
}

/// The dark base the view sits on. It keeps a hint of the theme's own colour, but a light theme may
/// not make it light: the text is measured against what the washes add on top of this.
pub fn base(pal: &Palette) -> Color32 {
    mix(pal.get("main"), Color32::BLACK, 0.85)
}

/// The lightest the backdrop can be at one point: every wash over the base at full strength. The
/// text is checked against this, so no moment of the loop can make it unreadable.
#[cfg(test)]
pub fn brightest(base: Color32, tint: [Color32; 3]) -> Color32 {
    let mut c = base;
    for (i, col) in tint.iter().enumerate() {
        c = mix(c, dim(*col), WASH_ALPHA[i]);
    }
    c
}

/// The lightest the plate under the text can be, and the lightest the disc under the close button.
#[cfg(test)]
pub fn under_text(base: Color32, tint: [Color32; 3]) -> Color32 {
    mix(brightest(base, tint), Color32::BLACK, PLATE_ALPHA)
}

#[cfg(test)]
pub fn under_close(base: Color32, tint: [Color32; 3]) -> Color32 {
    mix(brightest(base, tint), Color32::BLACK, CLOSE_ALPHA)
}

/// One soft round wash: strongest in the middle, nothing at the edge.
fn radial(p: &egui::Painter, c: egui::Pos2, r: f32, col: Color32, a: f32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(c, with_alpha(col, a));
    let n = 64;
    for k in 0..=n {
        let ang = k as f32 / n as f32 * std::f32::consts::TAU;
        mesh.colored_vertex(c + vec2(ang.cos(), ang.sin()) * r, with_alpha(col, 0.0));
    }
    for k in 1..=n as u32 {
        mesh.add_triangle(0, k, k + 1);
    }
    p.add(egui::Shape::mesh(mesh));
}

/// The backdrop: the cover's three colours as wide, soft washes that drift on long loops over a
/// dark base. Nothing flashes: the strength is fixed, only the places move, and slowly.
pub fn backdrop(p: &egui::Painter, rect: Rect, pal: &Palette, tint: [Color32; 3], t: f32) {
    p.rect_filled(rect, 0.0, base(pal));
    let reach = rect.width().max(rect.height());
    for (i, col) in tint.iter().enumerate() {
        let (px, py, period) = DRIFT[i];
        let a = t / period * std::f32::consts::TAU + i as f32 * 1.7;
        let cx = rect.left() + rect.width() * (px + 0.14 * a.sin());
        let cy = rect.top() + rect.height() * (py + 0.09 * (a * 0.8).cos());
        let rad = reach * (0.55 + 0.03 * (a * 0.6).sin());
        radial(p, egui::pos2(cx, cy), rad, dim(*col), WASH_ALPHA[i]);
    }
}

/// Draws the view inside `rect` and returns what the person asked for. `tint` is what the cover is
/// made of and `t` the seconds since start, so the backdrop drifts.
pub fn body(ui: &mut egui::Ui, rect: Rect, st: &PlayerState, pos: f64, images: &mut Images, pal: &Palette, tint: [Color32; 3], t: f32, deck: Option<f32>) -> Vec<Action> {
    let mut out: Vec<Action> = Vec::new();
    let base = base(pal);
    let text: Color32 = on_dark(pal.get("text"));
    let sub: Color32 = on_dark(pal.get("subtext"));
    let accent: Color32 = visible(pal.get("accent"), base);
    let card: Color32 = pal.get("card");
    let l = layout(rect);
    let p = ui.painter().clone();
    backdrop(&p, rect, pal, tint, t);
    // A soft dark plate behind the title, the artist, the line, the times and the buttons: the
    // colours stay strong around it, and every word stays readable on it.
    let plate = Rect::from_min_max(
        pos2(rect.center().x - l.text_w / 2.0 - 34.0, l.title_y - 30.0),
        pos2(rect.center().x + l.text_w / 2.0 + 34.0, l.buttons[1].bottom() + 22.0),
    );
    // Two wider, fainter copies make the plate fade into the colours instead of cutting them.
    for (grow, a) in [(34.0, 0.07), (17.0, 0.13)] {
        p.rect_filled(plate.expand(grow), 20.0 + grow, with_alpha(Color32::BLACK, a));
    }
    p.rect_filled(plate, 20.0, with_alpha(Color32::BLACK, PLATE_ALPHA));

    // The cover, large. An ad gets a plain square with AD on it, as in the player bar.
    if st.ad {
        p.rect_filled(l.cover, 10.0, card);
        p.text(l.cover.center(), Align2::CENTER_CENTER, "AD", bold(28.0), sub);
    } else if let Some(angle)=deck.filter(|_|!st.img.is_empty()) {
        let (j,d)=crate::themes::drastic::record_rects(l.cover);
        crate::themes::drastic::vinyl(&p,d,angle,accent);
        cover(&p,images,j,&st.img,0.,false,card,sub);
    } else {
        cover(&p, images, l.cover, &st.img, 10.0, false, card, sub);
    }

    let title = if st.ad {
        "Advertisement".to_string()
    } else if st.name.is_empty() {
        "Nothing playing".to_string()
    } else {
        st.name.clone()
    };
    text_clip(&p, pos2(rect.center().x, l.title_y), Align2::CENTER_CENTER, &title, bold(30.0), text, l.text_w);
    let line = if st.ad { "Spotify ad – plays in full".to_string() } else { crate::mini::artist_line(st) };
    text_clip(&p, pos2(rect.center().x, l.artist_y), Align2::CENTER_CENTER, &line, regular(17.0), sub, l.text_w);

    // The progress line: click or drag to another moment. An ad plays in full, so it has no handle.
    let dur = st.dur;
    let frac = if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let line_rect = Rect::from_center_size(l.bar.center(), vec2(l.bar.width(), 4.0));
    p.rect_filled(line_rect, 2.0, with_alpha(sub, 0.3));
    p.rect_filled(Rect::from_min_size(line_rect.min, vec2(line_rect.width() * frac, 4.0)), 2.0, accent);
    if !st.ad && dur > 0.0 && !st.uri.is_empty() {
        let resp = ui.interact(l.bar, ui.scope_id().with("full-bar"), Sense::click_and_drag());
        if resp.hovered() {
            p.circle_filled(pos2(line_rect.left() + line_rect.width() * frac, line_rect.center().y), 6.0, text);
        }
        if resp.clicked() || resp.drag_stopped() {
            if let Some(at) = resp.interact_pointer_pos() {
                let f = ((at.x - line_rect.left()) / line_rect.width()).clamp(0.0, 1.0);
                out.push(Action::Seek(f as f64));
            }
        }
    }
    p.text(pos2(l.bar.left(), l.times_y), Align2::LEFT_CENTER, fmt_ms(pos.max(0.0)), regular(13.0), sub);
    p.text(pos2(l.bar.right(), l.times_y), Align2::RIGHT_CENTER, fmt_ms(dur.max(0.0)), regular(13.0), sub);

    // The buttons: back, play or pause, forward, and the heart.
    let enabled = !st.ad;
    let drawn = [Icon::Prev, if st.playing { Icon::Pause } else { Icon::Play }, Icon::Next, if st.heart { Icon::HeartFilled } else { Icon::Heart }];
    let asked = [Action::Prev, Action::Toggle, Action::Next, Action::Heart];
    for i in 0..4 {
        let r = l.buttons[i];
        let hit = ui.interact(r, ui.scope_id().with(("full-btn", i)), if enabled { Sense::click() } else { Sense::hover() });
        if i == 1 {
            let fill = if !enabled {
                with_alpha(text, 0.4)
            } else if hit.hovered() {
                mix(text, Color32::WHITE, 0.3)
            } else {
                text
            };
            p.circle_filled(r.center(), r.width() / 2.0, fill);
            icons::paint(&p, Rect::from_center_size(r.center(), Vec2::splat(r.width() * 0.44)), drawn[i], on(text));
        } else {
            let c = if !enabled {
                with_alpha(sub, 0.4)
            } else if i == 3 && st.heart {
                accent
            } else if hit.hovered() {
                text
            } else {
                sub
            };
            icons::paint(&p, Rect::from_center_size(r.center(), Vec2::splat(r.width() * 0.62)), drawn[i], c);
        }
        if hit.clicked() && enabled {
            out.push(asked[i]);
        }
    }

    // The way out, in the corner, beside Escape.
    let close = ui.interact(l.close, ui.scope_id().with("full-close"), Sense::click());
    p.circle_filled(l.close.center(), 16.0, with_alpha(Color32::BLACK, CLOSE_ALPHA));
    p.circle_stroke(l.close.center(), 15.0, Stroke::new(1.0, with_alpha(sub, 0.4)));
    icons::paint(&p, Rect::from_center_size(l.close.center(), Vec2::splat(14.0)), Icon::Close, if close.hovered() { text } else { sub });
    if close.on_hover_text("Close the full screen (Escape)").clicked() {
        out.push(Action::Close);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spicetify::Extension;
    use std::path::PathBuf;

    fn setup_with(files: &[(&str, bool, bool)]) -> SpicetifySetup {
        let mut s = SpicetifySetup::default();
        s.extensions = files
            .iter()
            .map(|(file, enabled, on_disk)| Extension {
                file: file.to_string(),
                // The test binary's own file stands in for an extension that is really there.
                path: if *on_disk { Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")) } else { None },
                enabled_in_config: *enabled,
                description: String::new(),
            })
            .collect();
        s
    }

    /// Switching the extension on puts the button in the player bar; switching it off takes it away.
    #[test]
    fn the_button_follows_the_extension_switch() {
        let on = setup_with(&[(FILE, true, true)]);
        assert!(extension_on(&on), "on: the extension runs");
        assert!(icon_visible(&on), "on: the button shows");
        let off = setup_with(&[(FILE, false, true)]);
        assert!(!extension_on(&off));
        assert!(!icon_visible(&off), "off: the button goes");
        let gone = setup_with(&[(FILE, true, false)]);
        assert!(!icon_visible(&gone), "a name in the config without its file is not an extension that runs");
    }

    /// Another extension never brings this button, and this one never brings another's.
    #[test]
    fn only_this_extension_brings_the_button() {
        let other = setup_with(&[("popupLyrics.js", true, true), ("adblock.js", true, true)]);
        assert!(!icon_visible(&other));
        let both = setup_with(&[("popupLyrics.js", true, true), (FILE, true, true)]);
        assert!(icon_visible(&both));
    }

    /// The view is open only while the extension is on: switching it off closes it at once, and a
    /// view that was never opened never shows.
    #[test]
    fn switching_the_extension_off_closes_the_view() {
        assert!(view_open(true, true), "open, and the extension is on: the view stays");
        assert!(!view_open(true, false), "the extension went off: the view closes");
        assert!(!view_open(false, true), "the view was closed: it stays closed");
        assert!(!view_open(false, false));
    }

    fn area(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))
    }

    /// Every row of the view sits under the one before it and inside the window, at the smallest
    /// window Tonebox allows and on a large screen.
    #[test]
    fn the_view_fits_the_window() {
        for (w, h) in [(800.0, 600.0), (1440.0, 900.0), (1920.0, 1080.0)] {
            let r = area(w, h);
            let l = layout(r);
            assert!(l.cover.top() >= r.top(), "{w}x{h}: the cover starts inside");
            assert!(l.title_y > l.cover.bottom(), "{w}x{h}: the title is under the cover");
            assert!(l.artist_y > l.title_y, "{w}x{h}: the artist is under the title");
            assert!(l.bar.top() > l.artist_y, "{w}x{h}: the line is under the artist");
            assert!(l.times_y > l.bar.bottom(), "{w}x{h}: the times are under the line");
            assert!(l.buttons[0].top() > l.times_y, "{w}x{h}: the buttons are under the times");
            assert!(l.buttons[3].bottom() <= r.bottom(), "{w}x{h}: the buttons stay inside");
            assert!(l.close.right() <= r.right() && l.close.top() >= r.top(), "{w}x{h}: the close button is in the corner");
            for (i, b) in l.buttons.iter().enumerate() {
                assert!(b.left() >= r.left() && b.right() <= r.right(), "{w}x{h}: button {i} stays inside");
                if i > 0 {
                    assert!(b.left() > l.buttons[i - 1].right(), "{w}x{h}: button {i} is right of the one before it");
                }
            }
            assert!(l.text_w >= 200.0, "{w}x{h}: the title has room");
            assert_eq!(l.buttons[1].center().x, l.bar.center().x, "{w}x{h}: play is centred over the progress line");
            assert_eq!(l.buttons[1].center().x, r.center().x, "{w}x{h}: play is in the middle of the window");
        }
    }

    fn light_theme() -> Palette {
        let mut p = Palette::default_dark();
        for (k, c) in [
            ("main", Color32::from_rgb(250, 250, 250)),
            ("text", Color32::from_rgb(10, 10, 10)),
            ("subtext", Color32::from_rgb(70, 70, 70)),
            ("accent", Color32::from_rgb(200, 180, 0)),
            ("card", Color32::from_rgb(240, 240, 240)),
        ] {
            p.colors.insert(k.to_string(), c);
        }
        p
    }

    /// A cover can be almost white. The backdrop stays dark enough that the title, the artist and
    /// the times keep at least 4.5:1 at the brightest point of the loop, in a dark and in a light
    /// theme.
    #[test]
    fn the_text_stays_readable_on_every_cover() {
        let covers: [[Color32; 3]; 6] = [
            [Color32::WHITE; 3],
            [Color32::from_rgb(255, 240, 0); 3],
            [Color32::from_rgb(0, 255, 255); 3],
            [Color32::from_rgb(255, 40, 40), Color32::WHITE, Color32::from_rgb(255, 240, 0)],
            [Color32::from_rgb(20, 30, 25); 3],
            [Color32::from_rgb(120, 200, 255), Color32::from_rgb(60, 200, 120), Color32::from_rgb(230, 230, 230)],
        ];
        for pal in [Palette::default_dark(), light_theme()] {
            let base = base(&pal);
            for cover in covers {
                let worst = under_text(base, cover);
                let title = contrast(on_dark(pal.get("text")), worst);
                let artist = contrast(on_dark(pal.get("subtext")), worst);
                let times = contrast(on_dark(pal.get("subtext")), worst);
                let icon = contrast(on_dark(pal.get("subtext")), under_close(base, cover));
                println!(
                    "cover {cover:?}: title {title:.2}:1, artist {artist:.2}:1, times {times:.2}:1, close {icon:.2}:1 (worst plate {worst:?})"
                );
                assert!(title >= 4.5, "the title keeps 4.5:1: {title:.2}");
                assert!(artist >= 4.5, "the artist keeps 4.5:1: {artist:.2}");
                assert!(times >= 4.5, "the times keep 4.5:1: {times:.2}");
                assert!(icon >= 4.5, "the close button keeps 4.5:1: {icon:.2}");
                assert!(contrast(visible(pal.get("accent"), base), worst) >= 3.0, "the progress line and the heart show");
            }
        }
    }

    /// A bright cover is taken down to the light the backdrop may give; a dark one is left alone.
    #[test]
    fn a_bright_cover_is_taken_down() {
        assert!(luminance(dim(Color32::WHITE)) <= MAX_WASH_LUM + 0.001, "white comes down to the cap");
        assert!(luminance(dim(Color32::from_rgb(255, 240, 0))) <= MAX_WASH_LUM + 0.001);
        let dark = Color32::from_rgb(30, 40, 35);
        assert_eq!(dim(dark), dark, "a dark cover keeps its colour");
        assert!(luminance(dim(Color32::from_rgb(0, 255, 255))) <= MAX_WASH_LUM + 0.001);
    }

    /// The movement is slow on purpose: every wash loops for 47 seconds or longer, and none is so
    /// strong that a new cover looks like a flash.
    #[test]
    fn the_backdrop_moves_slowly() {
        for (_, _, period) in DRIFT {
            assert!(period >= 40.0, "a loop takes at least forty seconds: {period}");
        }
        for a in WASH_ALPHA {
            assert!(a <= 0.6 && a > 0.2, "a wash is strong enough to see and never solid: {a}");
        }
        assert!((33..=120).contains(&REPAINT_MS), "the view redraws between 8 and 30 frames a second: {REPAINT_MS}");
    }

    /// The extension Tonebox carries is its own file: it names itself, it follows the full screen
    /// state of Spotify's window, and it stops its timer when it goes away.
    /// This test checks the bundled text only, not JavaScript syntax or runtime behaviour.
    #[test]
    fn the_bundled_file_cleans_up_after_itself() {
        let js = crate::extensions::bundled(FILE).expect("Tonebox carries this extension");
        assert!(js.len() < 8_000, "the file stays small");
        assert!(js.contains("window.__toneboxFullAppDisplay"));
        assert!(js.contains("fullscreenchange"), "it follows Spotify's own full screen");
        assert!(js.contains("clearInterval(tick)"), "its timer stops with it");
        assert!(js.contains("removeEventListener"), "it takes its listener away");
        assert!(js.contains("NAME: Full App Display (Tonebox)"));
    }
}
