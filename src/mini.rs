//! The mini player: a small window with only the cover, the song, a progress line and the three
//! buttons a listener needs. It stays on top of other windows, so the player is never in the way.
//!
//! The window itself belongs to the app (a second viewport, like the lyrics window); this module
//! draws what is inside it and says what the person asked for, so the app can press the player's
//! own buttons. The numbers of the layout live in [`layout`], so the smallest window a person can
//! drag is checked by a test and not only by eye.

use eframe::egui::{self, Align2, Color32, Rect, Sense, Vec2, pos2, vec2};

use crate::bridge::PlayerState;
use crate::icons::{self, Icon};
use crate::images::Images;
use crate::spicetify::Palette;
use crate::ui_kit::{bold, fmt_ms, mix, on, regular, text_clip, with_alpha};

/// What the person asked for in the mini window.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Toggle,
    Next,
    Prev,
    Heart,
    /// Open the album of the song in the main window.
    OpenAlbum,
    /// Go to this share of the song (0 to 1).
    Seek(f64),
}

/// The mini window: whether it is open and where it stands.
#[derive(Clone, Debug)]
pub struct Mini {
    pub open: bool,
    /// x, y, width, height.
    pub rect: [f32; 4],
}

impl Default for Mini {
    fn default() -> Self {
        Self { open: false, rect: [0.0, 0.0, 368.0, 132.0] }
    }
}

impl Mini {
    /// The size the window gets, kept between a smallest and a largest that still show everything.
    pub fn size(rect: [f32; 4]) -> [f32; 2] {
        [rect[2].clamp(300.0, 640.0), rect[3].clamp(120.0, 240.0)]
    }

    /// `Name — Artist` for the window's title bar and the taskbar.
    pub fn caption(st: &PlayerState) -> String {
        if st.ad {
            return "Tonebox · Advertisement".into();
        }
        if st.name.is_empty() {
            return "Tonebox".into();
        }
        let a = artist_line(st);
        if a.is_empty() { format!("Tonebox · {}", st.name) } else { format!("Tonebox · {} — {a}", st.name) }
    }
}

/// The artists of the song that plays, on one line.
pub fn artist_line(st: &PlayerState) -> String {
    st.artists.iter().map(|a| a.name.trim()).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ")
}

/// The progress line can be used: there is a song with a length, and it is not an ad. Spotify's ads
/// play in full, so nothing in this window skips or moves one.
pub fn can_seek(st: &PlayerState) -> bool {
    !st.ad && st.dur > 0.0 && !st.uri.is_empty()
}

/// The heart can be used: there is a real song to save.
pub fn can_like(st: &PlayerState) -> bool {
    !st.ad && !st.uri.is_empty()
}

/// Where everything sits inside the window. `top` is the top of the stack of rows beside the cover,
/// so a taller window keeps the rows together instead of spreading them out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub pad: f32,
    /// The cover's square, and the height of the row stack.
    pub cover: Rect,
    pub text_x: f32,
    pub text_w: f32,
    pub title_y: f32,
    pub artist_y: f32,
    /// The hit area of the progress line.
    pub bar: Rect,
    pub times_y: f32,
    pub buttons_y: f32,
}

/// The row stack needs this much height: title, artist, progress line, times, buttons.
const STACK_H: f32 = 120.0;

/// The layout for a window of this size.
pub fn layout(rect: Rect) -> Layout {
    let pad = 12.0;
    let side = (rect.height() - pad * 2.0).clamp(48.0, 108.0);
    let top = rect.top() + pad + ((rect.height() - pad * 2.0 - STACK_H).max(0.0) / 2.0);
    let text_x = rect.left() + pad + side + 14.0;
    let text_w = (rect.right() - pad - text_x).max(80.0);
    Layout {
        pad,
        cover: Rect::from_min_size(pos2(rect.left() + pad, rect.top() + (rect.height() - side) / 2.0), Vec2::splat(side)),
        text_x,
        text_w,
        title_y: top + 9.0,
        artist_y: top + 28.0,
        // A 12 point hit area around a 3 point line, so it is easy to grab with a mouse.
        bar: Rect::from_center_size(pos2(text_x + text_w / 2.0, top + 44.0), vec2(text_w, 12.0)),
        times_y: top + 56.0,
        buttons_y: top + 80.0,
    }
}

/// Draws the inside of the mini window and returns what the person asked for.
pub fn body(ui: &mut egui::Ui, st: &PlayerState, pos: f64, images: &mut Images, pal: &Palette) -> Vec<Action> {
    themed_body(ui, st, pos, images, pal, true)
}

/// Reuse the transport in StarryNight’s transparent right-column dock.
pub fn themed_body(ui: &mut egui::Ui, st: &PlayerState, pos: f64, images: &mut Images, pal: &Palette, opaque: bool) -> Vec<Action> {
    let mut out: Vec<Action> = Vec::new();
    let text: Color32 = pal.get("text");
    let sub: Color32 = pal.get("subtext");
    let accent: Color32 = pal.get("accent");
    let card: Color32 = pal.get("card");
    let rect = ui.max_rect();
    let l = layout(rect);
    if opaque { ui.painter().rect_filled(rect, 0.0, pal.get("main")); }
    let p = ui.painter().clone();

    // Cover: the way to the album. An ad gets a plain square with AD on it.
    let cover = ui.interact(l.cover, ui.scope_id().with("mini-cover"), Sense::click());
    if st.ad {
        p.rect_filled(l.cover, 6.0, card);
        p.text(l.cover.center(), Align2::CENTER_CENTER, "AD", bold(14.0), sub);
    } else {
        crate::ui_kit::cover(&p, images, l.cover, &st.img, 6.0, false, card, sub);
        if cover.hovered() {
            p.rect_filled(l.cover, 6.0, with_alpha(Color32::BLACK, 0.18));
        }
        if cover.on_hover_text("Open the album").clicked() && !st.album.uri.is_empty() {
            out.push(Action::OpenAlbum);
        }
    }

    let (x, w) = (l.text_x, l.text_w);
    let title = if st.ad {
        "Advertisement".to_string()
    } else if st.name.is_empty() {
        "Nothing playing".to_string()
    } else {
        st.name.clone()
    };
    text_clip(&p, pos2(x, l.title_y), Align2::LEFT_CENTER, &title, bold(15.0), text, w);
    let line = if st.ad { "Spotify ad – plays in full".to_string() } else { artist_line(st) };
    text_clip(&p, pos2(x, l.artist_y), Align2::LEFT_CENTER, &line, regular(13.0), sub, w);

    // Progress: a thin line that can be clicked or dragged to another moment. A song without a
    // length, and an ad, get the line without the handle.
    let dur = st.dur;
    let frac = if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let line_rect = Rect::from_center_size(l.bar.center(), vec2(w, 3.0));
    p.rect_filled(line_rect, 1.5, with_alpha(sub, 0.3));
    p.rect_filled(Rect::from_min_size(line_rect.min, vec2(w * frac, 3.0)), 1.5, accent);
    if can_seek(st) {
        let resp = ui.interact(l.bar, ui.scope_id().with("mini-bar"), Sense::click_and_drag());
        if resp.hovered() {
            p.rect_filled(line_rect, 1.5, accent);
            p.circle_filled(pos2(line_rect.left() + w * frac, line_rect.center().y), 4.0, text);
        }
        if resp.clicked() || resp.drag_stopped() {
            if let Some(at) = resp.interact_pointer_pos() {
                let f = ((at.x - line_rect.left()) / line_rect.width()).clamp(0.0, 1.0);
                out.push(Action::Seek(f as f64));
            }
        }
    }
    p.text(pos2(x, l.times_y), Align2::LEFT_CENTER, fmt_ms(pos.max(0.0)), regular(12.0), sub);
    p.text(pos2(x + w, l.times_y), Align2::RIGHT_CENTER, fmt_ms(dur.max(0.0)), regular(12.0), sub);

    // The buttons: back, play or pause, forward, and the heart on the right.
    let by = l.buttons_y;
    let mut bx = x + 14.0;
    for (icon, act) in [(Icon::Prev, Action::Prev), (if st.playing { Icon::Pause } else { Icon::Play }, Action::Toggle), (Icon::Next, Action::Next)] {
        let r = Rect::from_center_size(pos2(bx, by), Vec2::splat(28.0));
        let hit = ui.interact(r, ui.scope_id().with(("mini-btn", bx as i32)), Sense::click());
        if icon == Icon::Play || icon == Icon::Pause {
            p.circle_filled(r.center(), 15.0, if hit.hovered() { mix(text, Color32::WHITE, 0.3) } else { text });
            icons::paint(&p, Rect::from_center_size(r.center(), Vec2::splat(13.0)), icon, on(text));
        } else {
            let c = if hit.hovered() { text } else { sub };
            icons::paint(&p, Rect::from_center_size(r.center(), Vec2::splat(18.0)), icon, c);
        }
        if hit.clicked() {
            out.push(act);
        }
        bx += 34.0;
    }
    if can_like(st) {
        let hr = Rect::from_center_size(pos2(rect.right() - l.pad - 12.0, by), Vec2::splat(26.0));
        let hhit = ui.interact(hr, ui.scope_id().with("mini-heart"), Sense::click());
        let hc = if st.heart { accent } else if hhit.hovered() { text } else { sub };
        icons::paint(&p, Rect::from_center_size(hr.center(), Vec2::splat(16.0)), if st.heart { Icon::HeartFilled } else { Icon::Heart }, hc);
        if hhit.on_hover_text(if st.heart { "Remove from Liked Songs" } else { "Save to Liked Songs" }).clicked() {
            out.push(Action::Heart);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::Named;

    fn state(name: &str, artists: &[&str]) -> PlayerState {
        PlayerState {
            name: name.to_string(),
            uri: format!("spotify:track:{name}"),
            dur: 213_560.0,
            artists: artists.iter().map(|a| Named { name: a.to_string(), uri: String::new() }).collect(),
            ..Default::default()
        }
    }

    fn area(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h))
    }

    #[test]
    fn the_window_title_names_the_song_and_its_artists() {
        let st = state("Never Gonna Give You Up", &["Rick Astley"]);
        assert_eq!(Mini::caption(&st), "Tonebox · Never Gonna Give You Up — Rick Astley");
        assert_eq!(artist_line(&st), "Rick Astley");
    }

    #[test]
    fn two_artists_share_one_line() {
        let st = state("Under Pressure", &["Queen", "David Bowie"]);
        assert_eq!(artist_line(&st), "Queen, David Bowie");
    }

    #[test]
    fn an_empty_player_still_has_a_title() {
        let st = PlayerState::default();
        assert_eq!(Mini::caption(&st), "Tonebox");
        let ad = PlayerState { ad: true, ..Default::default() };
        assert_eq!(Mini::caption(&ad), "Tonebox · Advertisement");
    }

    #[test]
    fn the_window_keeps_a_workable_size() {
        assert_eq!(Mini::size([0.0, 0.0, 10.0, 10.0]), [300.0, 120.0]);
        assert_eq!(Mini::size([0.0, 0.0, 5000.0, 5000.0]), [640.0, 240.0]);
    }

    /// The smallest window still shows every row, one under the other and inside the frame.
    #[test]
    fn the_smallest_window_fits_every_row() {
        for (w, h) in [(300.0, 120.0), (368.0, 132.0), (640.0, 240.0)] {
            let r = area(w, h);
            let l = layout(r);
            assert!(l.text_w >= 120.0, "{w}x{h}: the title has room ({})", l.text_w);
            assert!(l.cover.right() < l.text_x, "{w}x{h}: the cover sits left of the text");
            assert!(l.artist_y > l.title_y, "{w}x{h}: the artist is under the title");
            assert!(l.bar.top() > l.artist_y + 6.0, "{w}x{h}: the line is under the artist");
            assert!(l.times_y > l.bar.bottom(), "{w}x{h}: the times are under the line");
            assert!(l.buttons_y - 14.0 > l.times_y + 6.0, "{w}x{h}: the buttons are under the times");
            assert!(l.buttons_y + 14.0 <= r.bottom() - l.pad + 0.5, "{w}x{h}: the buttons stay inside");
            assert!(l.cover.bottom() <= r.bottom() - l.pad + 0.5, "{w}x{h}: the cover stays inside");
        }
    }

    /// An ad is Spotify's own: the window shows it, and offers nothing that moves or saves it.
    #[test]
    fn an_ad_offers_no_seek_and_no_heart() {
        let ad = PlayerState { ad: true, uri: "spotify:ad:1".into(), name: "Ad".into(), dur: 30_000.0, ..Default::default() };
        assert!(!can_seek(&ad), "an ad plays in full");
        assert!(!can_like(&ad), "an ad cannot be saved");
        let song = state("Song", &["Artist"]);
        assert!(can_seek(&song));
        assert!(can_like(&song));
    }

    /// A song whose length Spotify has not sent yet has no share to divide by.
    #[test]
    fn a_song_without_a_length_does_not_divide_by_zero() {
        let st = PlayerState { name: "Song".into(), uri: "spotify:track:x".into(), dur: 0.0, ..Default::default() };
        assert!(!can_seek(&st), "without a length there is nothing to drag");
        assert!(can_like(&st), "it can still be saved");
        assert_eq!(fmt_ms(st.dur), "0:00");
    }

    /// Nothing plays: the window still names itself and offers no seek.
    #[test]
    fn an_empty_player_offers_no_seek() {
        let st = PlayerState::default();
        assert!(!can_seek(&st));
        assert!(!can_like(&st));
        assert_eq!(layout(area(300.0, 120.0)).text_w >= 120.0, true);
    }
}
