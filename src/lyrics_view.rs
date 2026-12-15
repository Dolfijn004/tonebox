//! The lyrics view: its backdrop, its lines and how the list glides.
//!
//! Everything here is drawing and motion. When a line starts comes from `Lyrics::line_at` and
//! from the player's position, exactly as before; this module only decides where the lines sit
//! on screen and how they look.
//!
//! The lines are laid out once per song, width and theme, and only the rows in view are painted,
//! so a fast, long song costs the same per frame as a short one.

use std::sync::Arc;
use std::time::Instant;

use eframe::egui::{self, Color32, Galley, Painter, Rect, Sense, Ui, pos2, vec2};

use crate::fullscreen::{contrast, luminance};
use crate::lyrics::Lyrics;
use crate::ui_kit::{bold, crisp_size, fmt_ms, mix, regular, with_alpha};

/// The reading column never gets wider than this, so a 3440-wide window is as easy to read as a
/// small one. The active line sits in the middle of this column.
pub const COL_MAX: f32 = 760.0;

/// How often the backdrop redraws while its colours drift: 15 frames a second, the same calm
/// pace as the full screen.
pub const DRIFT_MS: u64 = 66;

/// The idle line is 14 px in a narrow column and 24 px in a wide one; the active line is 1.5
/// times as large.
const MIN_REST: f32 = 14.0;
const MAX_REST: f32 = 24.0;
const ACTIVE_SCALE: f32 = 1.5;

/// How fast the list catches up with the active line: 95% in about half a second.
const SCROLL_TAU: f32 = 0.18;

/// How long the new active line takes to reach its full colour and glow.
const FADE_S: f32 = 0.22;

/// The strength of the three washing colours: dark themes first, light themes second.
const WASH_DARK: [f32; 3] = [0.26, 0.20, 0.14];
const WASH_LIGHT: [f32; 3] = [0.22, 0.16, 0.10];
/// The darkest a washing colour may be on a dark theme, as WCAG relative luminance.
const WASH_MAX_LUM: f32 = 0.18;
/// The soft veil of the page colour over the washes, top and bottom of the page.
const VEIL_TOP: f32 = 0.18;
const VEIL_BOTTOM: f32 = 0.50;
/// How strong the blurred cover is, on a dark theme and on a light one.
const BLUR_DARK: f32 = 0.22;
const BLUR_LIGHT: f32 = 0.10;

/// Where the three washes sit and how long each takes around the page, in seconds. Different
/// periods keep the pattern from repeating quickly, and slow movement keeps it calm.
const DRIFT: [(f32, f32, f32); 3] = [(0.24, 0.34, 53.0), (0.78, 0.28, 71.0), (0.56, 0.80, 89.0)];

/// The colours of the page, taken from the active theme so the lyrics look like the rest of
/// Tonebox in every dark and light theme.
#[derive(Clone, Copy)]
pub struct Style {
    pub text: Color32,
    pub sub: Color32,
    pub accent: Color32,
    pub base: Color32,
    pub card: Color32,
    pub ppp: f32,
    /// A light theme: the page is light and the words are dark.
    pub light: bool,
}

impl Style {
    pub fn new(text: Color32, sub: Color32, accent: Color32, base: Color32, card: Color32, ppp: f32) -> Self {
        Style { text, sub, accent, base, card, ppp, light: luminance(base) > 0.40 }
    }

    /// The colour of the lines around the active one: mostly the theme's text colour, a little
    /// quieter with the theme's second colour.
    pub fn rest_color(&self) -> Color32 {
        mix(self.text, self.sub, 0.20)
    }

    /// The active line: the text colour with a hint of the accent, lifted if an extreme cover
    /// would make it too faint.
    pub fn active_color(&self) -> Color32 {
        self.readable(mix(self.text, self.accent, 0.18), 4.5)
    }

    /// The word that is being sung: a stronger share of the accent, still readable on its own.
    pub fn word_color(&self) -> Color32 {
        self.readable(mix(self.text, self.accent, 0.65), 4.5)
    }

    /// The background of the worst case at one point: the brightest cover on a dark theme, the
    /// darkest cover on a light one.
    fn extreme_bg(&self) -> Color32 {
        let ext = if self.light { Color32::BLACK } else { Color32::WHITE };
        let mut c = self.base;
        c = over(c, ext, if self.light { BLUR_LIGHT } else { BLUR_DARK });
        for i in 0..3 {
            c = over(c, wash_color(ext, self), if self.light { WASH_LIGHT[i] } else { WASH_DARK[i] });
        }
        over(c, self.base, VEIL_TOP)
    }

    /// Pulls a colour towards black (light theme) or white (dark theme) until it reads against
    /// the worst case at `target`:1.
    fn readable(&self, mut c: Color32, target: f32) -> Color32 {
        let bg = self.extreme_bg();
        for _ in 0..24 {
            if contrast(c, bg) >= target {
                break;
            }
            c = if self.light { mix(c, Color32::BLACK, 0.12) } else { mix(c, Color32::WHITE, 0.12) };
        }
        c
    }
}

fn over(bg: Color32, fg: Color32, a: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 * (1.0 - a) + y as f32 * a).round() as u8;
    Color32::from_rgb(f(bg.r(), fg.r()), f(bg.g(), fg.g()), f(bg.b(), fg.b()))
}

/// The reading column: centred in the view, never wider than `COL_MAX`. Returns its left edge
/// and width, both in points.
pub fn column(avail_w: f32, compact: bool) -> (f32, f32) {
    let pad = if compact { 14.0 } else { (avail_w * 0.07).clamp(14.0, 120.0) };
    let w = (avail_w - pad * 2.0).clamp(120.0, COL_MAX);
    ((avail_w - w) * 0.5, w)
}

/// The type sizes for a column, on whole device pixels so the theme's zoom keeps the text crisp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    pub rest: f32,
    pub active: f32,
    pub gap: f32,
}

pub fn sizes(col_w: f32, ppp: f32) -> Sizes {
    let unit = (col_w / 30.0).clamp(MIN_REST, MAX_REST);
    Sizes {
        rest: crisp_size(unit, ppp),
        active: crisp_size(unit * ACTIVE_SCALE, ppp),
        gap: (unit * 0.85).clamp(10.0, 22.0),
    }
}

/// How visible a line is by its distance from the active line: the neighbours are dimmer than
/// the active line but still clearly readable, and lines further away fade gently.
pub fn rest_alpha(dist: f32) -> f32 {
    if dist <= 0.0 {
        return 0.86;
    }
    (0.38 + 0.46 * (-(dist - 1.0) / 2.4).exp()).min(0.86)
}

/// A cover colour taken down to the light a dark page may give it, keeping its hue.
fn dim_to(c: Color32, cap: f32) -> Color32 {
    let scaled = |f: f32| Color32::from_rgb((c.r() as f32 * f) as u8, (c.g() as f32 * f) as u8, (c.b() as f32 * f) as u8);
    let mut f = 1.0f32;
    while f > 0.02 && luminance(scaled(f)) > cap {
        f -= 0.02;
    }
    scaled(f)
}

/// One washing colour, ready to lie on the page: muted to a soft light on a dark theme, lifted
/// towards white on a light one so dark words stay readable over it.
pub fn wash_color(c: Color32, style: &Style) -> Color32 {
    if style.light { mix(c, Color32::WHITE, 0.55) } else { dim_to(c, WASH_MAX_LUM) }
}

/// One soft round wash: strongest in the middle, nothing at the edge.
fn radial(p: &Painter, c: egui::Pos2, r: f32, col: Color32, a: f32) {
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

/// The moving backdrop: the blurred cover, the cover's three colours drifting slowly over it
/// and a quiet veil of the theme's colour. The same family as the full screen, in the active
/// theme's colours, light or dark.
pub fn backdrop(p: &Painter, rect: Rect, style: &Style, tint: Option<[Color32; 3]>, blur: Option<egui::TextureId>, t: f32) {
    p.rect_filled(rect, 0.0, style.base);
    if let Some(tex) = blur {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let a = if style.light { BLUR_LIGHT } else { BLUR_DARK };
        let white = Color32::from_rgba_unmultiplied(255, 255, 255, (a * 255.0) as u8);
        p.add(egui::Shape::Rect(egui::epaint::RectShape::filled(rect, egui::CornerRadius::ZERO, white).with_texture(tex, uv)));
    }
    let cols = tint.unwrap_or_else(|| [style.accent, style.card, mix(style.accent, style.card, 0.5)]);
    let reach = rect.width().max(rect.height());
    for (i, col) in cols.iter().enumerate() {
        let (px, py, period) = DRIFT[i];
        let a = t / period * std::f32::consts::TAU + i as f32 * 1.7;
        let cx = rect.left() + rect.width() * (px + 0.13 * a.sin());
        let cy = rect.top() + rect.height() * (py + 0.08 * (a * 0.8).cos());
        let rad = reach * (0.58 + 0.03 * (a * 0.6).sin());
        let alpha = if style.light { WASH_LIGHT[i] } else { WASH_DARK[i] };
        radial(p, pos2(cx, cy), rad, wash_color(*col, style), alpha);
    }
    // A soft veil of the page colour, a little stronger towards the bottom, keeps the words
    // clear of the colours without hiding them.
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), with_alpha(style.base, VEIL_TOP));
    mesh.colored_vertex(rect.right_top(), with_alpha(style.base, VEIL_TOP));
    mesh.colored_vertex(rect.right_bottom(), with_alpha(style.base, VEIL_BOTTOM));
    mesh.colored_vertex(rect.left_bottom(), with_alpha(style.base, VEIL_BOTTOM));
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
}

/// The song's progress under its title: a thin track, the accent fill and a soft head.
pub fn progress(p: &Painter, rect: Rect, frac: f32, accent: Color32, sub: Color32) {
    let bar = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));
    p.rect_filled(bar, 2.0, with_alpha(sub, 0.20));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let head = pos2(bar.left() + bar.width() * f, bar.center().y);
        p.rect_filled(Rect::from_min_max(bar.min, pos2(head.x, bar.bottom())), 2.0, accent);
        p.circle_filled(head, 7.0, with_alpha(accent, 0.16));
        p.circle_filled(head, 3.0, accent);
    }
}

// ---------------------------------------------------------------- the lines

/// One line in its two looks, laid out once and kept as long as the song, the width, the theme
/// and the size stay the same. `box_h` is the space the line's text needs in its largest look;
/// the resting version is centred in it, so the rows never move when the active line changes.
struct Row {
    rest: Arc<Galley>,
    active: Arc<Galley>,
    top: f32,
    box_h: f32,
    slot: f32,
}

struct Cache {
    key: u64,
    rows: Vec<Row>,
    rows_total: f32,
    /// The active line's word-by-word layout, kept for the line and word it was built for.
    word: Option<((usize, usize), Arc<Galley>)>,
}

impl Cache {
    fn empty() -> Self {
        Cache { key: 0, rows: Vec::new(), rows_total: 0.0, word: None }
    }
}

/// The state of one lyrics list (the page and its own window each have one): which line is lit,
/// where the list is scrolled to and where it is gliding to.
pub struct Scroll {
    line: Option<usize>,
    /// When the active line changed, so its colour and glow can fade in calmly.
    lit_at: Instant,
    scroll: f32,
    target: f32,
    /// The person scrolled by hand: the list stays where they put it until the next line.
    manual: bool,
    anim_at: Instant,
    cache: Cache,
}

impl Scroll {
    pub fn new() -> Self {
        Scroll { line: None, lit_at: Instant::now(), scroll: 0.0, target: 0.0, manual: false, anim_at: Instant::now(), cache: Cache::empty() }
    }

    /// True when the list has reached the active line (or has no timed line to follow), so a
    /// screenshot can be taken at a calm moment.
    pub fn settled(&self, timed: bool) -> bool {
        !timed || (self.line.is_some() && (self.scroll - self.target).abs() < 0.5)
    }
}

/// Where the list has to scroll to put this row in the middle of the view, kept inside the
/// list's own bounds.
pub fn target_offset(top_pad: f32, row_top: f32, box_h: f32, view_h: f32, total_h: f32) -> f32 {
    (top_pad + row_top + box_h * 0.5 - view_h * 0.5).clamp(0.0, (total_h - view_h).max(0.0))
}

/// One calm step of the list towards the active line. No overshoot and no jump, whatever the
/// frame time or how quickly the lines follow each other.
pub fn step_toward(scroll: f32, target: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return scroll;
    }
    let k = 1.0 - (-(dt.min(0.1)) / SCROLL_TAU).exp();
    let next = scroll + (target - scroll) * k;
    if (target - next).abs() <= 0.2 { target } else { next }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn snap(v: f32, ppp: f32) -> f32 {
    let ppp = ppp.max(0.1);
    (v * ppp).round() / ppp
}

fn layout_key(epoch: u64, col_w: f32, style: &Style, timed: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    epoch.hash(&mut h);
    col_w.to_bits().hash(&mut h);
    style.ppp.to_bits().hash(&mut h);
    style.light.hash(&mut h);
    timed.hash(&mut h);
    for c in [style.text, style.sub, style.accent, style.base] {
        (c.r(), c.g(), c.b(), c.a()).hash(&mut h);
    }
    h.finish()
}

fn single_job(text: &str, font: egui::FontId, spacing: f32, wrap: egui::text::TextWrapping) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_string(),
        egui::text::TextFormat { font_id: font, color: Color32::PLACEHOLDER, extra_letter_spacing: spacing, ..Default::default() },
    );
    job.wrap = wrap;
    job
}

/// A lyrics line split into runs of spaces and runs of other characters. The n-th run that is
/// not spaces is word n, which is how a word moment finds its place in the line. The text stays
/// exactly as it is, so the line does not shift when one word is drawn on its own.
fn line_runs(s: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for ch in s.chars() {
        let space = ch.is_whitespace();
        match out.last_mut() {
            Some((text, was_space)) if *was_space == space => text.push(ch),
            _ => out.push((ch.to_string(), space)),
        }
    }
    out
}

fn build_rows(p: &Painter, l: &Lyrics, col_w: f32, sz: Sizes, timed: bool) -> (Vec<Row>, f32) {
    let wrap = egui::text::TextWrapping { max_width: col_w, ..Default::default() };
    let mut out = Vec::with_capacity(l.lines.len());
    let mut top = 0.0;
    for line in &l.lines {
        let rest = p.layout_job(single_job(&line.words, regular(sz.rest), 0.05, wrap.clone()));
        let active = p.layout_job(single_job(&line.words, bold(sz.active), 0.15, wrap.clone()));
        let h_rest = rest.size().y.max(sz.rest);
        let h_active = active.size().y.max(sz.active);
        let box_h = if timed { h_active } else { h_rest };
        let slot = box_h + sz.gap;
        out.push(Row { rest, active, top, box_h, slot });
        top += slot;
    }
    (out, top)
}

fn build_word(p: &Painter, runs: &[(String, bool)], word: usize, sz: Sizes, col_w: f32, style: &Style) -> Arc<Galley> {
    let wrap = egui::text::TextWrapping { max_width: col_w, ..Default::default() };
    let mut job = egui::text::LayoutJob::default();
    let mut k = 0usize;
    for (part, space) in runs {
        let here = !*space && k == word;
        let color = if here { style.word_color() } else { Color32::PLACEHOLDER };
        job.append(part, 0.0, egui::text::TextFormat { font_id: bold(sz.active), color, extra_letter_spacing: 0.15, ..Default::default() });
        if !*space {
            k += 1;
        }
    }
    job.wrap = wrap;
    p.layout_job(job)
}

/// Draws the lyrics lines and glides the list to the active line. Returns the line the person
/// clicked, if any; the caller jumps there.
#[allow(clippy::too_many_arguments)]
pub fn lines(
    ui: &mut Ui,
    l: &Lyrics,
    st: &mut Scroll,
    style: &Style,
    epoch: u64,
    col_w: f32,
    view_h: f32,
    pos: f64,
    less_motion: bool,
    salt: &'static str,
) -> Option<usize> {
    let timed = l.timed();
    let sz = sizes(col_w, style.ppp);
    let key = layout_key(epoch, col_w, style, timed);
    if key != st.cache.key {
        let (rows, rows_total) = build_rows(ui.painter(), l, col_w, sz, timed);
        st.cache = Cache { key, rows, rows_total, word: None };
        st.line = None;
        st.scroll = 0.0;
        st.target = 0.0;
        st.manual = false;
        st.anim_at = Instant::now();
    }
    if st.cache.rows.is_empty() {
        return None;
    }

    let cur = l.line_at(pos);
    if cur != st.line {
        st.line = cur;
        st.manual = false;
        st.lit_at = Instant::now();
    }

    // The first and last lines can come to the middle too, so the active line is always easy to
    // find, wherever it is in the song.
    let first_box = st.cache.rows[0].box_h;
    let last_box = st.cache.rows[st.cache.rows.len() - 1].box_h;
    // A timed song keeps the active line in the middle, also at the very first and last line.
    // Untimed lines simply start at the top, without a half page of air above them.
    let top_pad = if timed { ((view_h - first_box) * 0.5).max(0.0) } else { 12.0 };
    let bottom_pad = if timed { ((view_h - last_box) * 0.5).max(0.0) } else { 24.0 };
    let total_h = top_pad + st.cache.rows_total + bottom_pad;
    let desired = cur.map(|c| {
        let r = &st.cache.rows[c];
        target_offset(top_pad, r.top, r.box_h, view_h, total_h)
    });

    // A scroll of the wheel takes the list away from the song until the next line starts.
    let hover_list = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| ui.max_rect().contains(p));
    let wheel = ui.input(|i| i.smooth_scroll_delta.y.abs() > 0.1);
    if hover_list && wheel {
        st.manual = true;
    }

    let now = Instant::now();
    let dt = (now - st.anim_at).as_secs_f32().clamp(0.0, 0.1);
    st.anim_at = now;
    let mut force = false;
    if let Some(target) = desired {
        st.target = target;
        if !st.manual {
            if less_motion {
                st.scroll = target;
            } else if (target - st.scroll).abs() > 0.25 {
                st.scroll = step_toward(st.scroll, target, dt);
                ui.ctx().request_repaint();
            } else {
                st.scroll = target;
            }
            force = true;
        }
    }

    // The word being sung on the active line, when the line has one moment per word. A list
    // whose words do not line up lights nothing, so the page never colours the wrong word.
    let active_runs: Option<(Vec<(String, bool)>, usize)> = match cur {
        Some(c) if timed => {
            let line = &l.lines[c];
            if line.word_timed() {
                let runs = line_runs(&line.words);
                let words = runs.iter().filter(|(_, s)| !*s).count();
                let moments = line.syllables.iter().filter(|s| !s.text.trim().is_empty()).count();
                if words > 0 && words == moments {
                    l.word_at(c, pos).map(|w| (runs, w))
                } else {
                    None
                }
            } else {
                None
            }
        }
        _ => None,
    };
    if let (Some(c), Some((runs, w))) = (cur, &active_runs) {
        let want = (c, *w);
        if st.cache.word.as_ref().map(|(k, _)| *k) != Some(want) {
            st.cache.word = Some((want, build_word(ui.painter(), runs, *w, sz, col_w, style)));
        }
    }
    let word_galley = match (cur, &active_runs) {
        (Some(c), Some((_, w))) if st.cache.word.as_ref().is_some_and(|(k, _)| *k == (c, *w)) => st.cache.word.as_ref().map(|(_, g)| g.clone()),
        _ => None,
    };

    let now_secs = ui.input(|i| i.time) as f32;
    let pulse = if less_motion { 1.0 } else { 0.9 + 0.1 * (now_secs * 1.3).sin() };
    let lit_t = if less_motion { 1.0 } else { smooth((now - st.lit_at).as_secs_f32() / FADE_S) };
    let rest_col = style.rest_color();
    let active_col = style.active_color();
    let lit_col = mix(with_alpha(rest_col, rest_alpha(1.0)), active_col, lit_t);

    let mut area = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]);
    if force {
        area = area.vertical_scroll_offset(st.scroll);
    }
    let mut clicked: Option<usize> = None;
    let out = area.show(ui, |ui| {
        let clip = ui.clip_rect();
        let content_w = ui.available_width();
        let (content_rect, _) = ui.allocate_exact_size(vec2(content_w, total_h), Sense::hover());
        let col_left = snap(content_rect.left() + ((content_rect.width() - col_w) * 0.5).max(0.0), style.ppp);
        let rows = &st.cache.rows;
        for (i, row) in rows.iter().enumerate() {
            let row_top = content_rect.top() + top_pad + row.top;
            if row_top + row.slot < clip.top() - 32.0 {
                continue;
            }
            if row_top > clip.bottom() + 32.0 {
                break;
            }
            let lit = Some(i) == cur;
            let hover_rect = Rect::from_min_size(pos2(col_left, row_top), vec2(col_w, row.box_h));
            let sense = if timed { Sense::click() } else { Sense::hover() };
            let resp = ui.interact(Rect::from_min_size(pos2(col_left, row_top), vec2(col_w, row.slot)), ui.make_persistent_id(("lyrics-line", salt, i)), sense);
            let galley = if lit { word_galley.clone().unwrap_or_else(|| row.active.clone()) } else { row.rest.clone() };
            let gy = snap(row_top + (row.box_h - galley.size().y) * 0.5, style.ppp);
            let gpos = pos2(col_left, gy);
            let p = ui.painter();
            if lit {
                let box_rect = Rect::from_min_size(pos2(col_left - 16.0, gy - 8.0), vec2((galley.size().x + 32.0).min(col_w + 32.0), galley.size().y + 16.0));
                let c = box_rect.center();
                let rx = (box_rect.width() * 0.55 + 40.0).max(120.0);
                let ry = (box_rect.height() * 1.25 + 18.0).max(36.0);
                let line_glow = if word_galley.is_some() { 0.10 } else { 0.17 };
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(c, with_alpha(style.accent, line_glow * pulse * lit_t));
                let n = 32;
                for k in 0..=n {
                    let a = k as f32 / n as f32 * std::f32::consts::TAU;
                    mesh.colored_vertex(c + vec2(a.cos() * rx, a.sin() * ry), with_alpha(style.accent, 0.0));
                }
                for k in 1..=n as u32 {
                    mesh.add_triangle(0, k, k + 1);
                }
                p.add(egui::Shape::mesh(mesh));
                p.rect_filled(box_rect, 14.0, with_alpha(style.accent, 0.07 * pulse * lit_t));
                // The word that is sung gets a small glow of its own in the accent colour.
                if let (Some((runs, w)), Some(wg)) = (&active_runs, &word_galley) {
                    let (mut chars, mut k) = (0usize, 0usize);
                    let (mut from, mut to) = (0usize, 0usize);
                    for (part, space) in runs {
                        let n = part.chars().count();
                        if !*space {
                            if k == *w {
                                from = chars;
                                to = chars + n;
                            }
                            k += 1;
                        }
                        chars += n;
                    }
                    let a = wg.pos_from_cursor(egui::text::CCursor::new(from));
                    let b = wg.pos_from_cursor(egui::text::CCursor::new(to));
                    if (a.top() - b.top()).abs() < 1.0 && !less_motion {
                        let wr = Rect::from_min_max(pos2(a.left(), a.top()), pos2(b.left(), b.bottom())).translate(gpos.to_vec2());
                        let wc = wr.center();
                        let rx = wr.width() * 0.55 + 16.0;
                        let ry = (wr.height() * 0.9).max(12.0);
                        let mut wm = egui::Mesh::default();
                        wm.colored_vertex(wc, with_alpha(style.accent, 0.30 * pulse * lit_t));
                        for k in 0..=20 {
                            let ang = k as f32 / 20.0 * std::f32::consts::TAU;
                            wm.colored_vertex(wc + vec2(ang.cos() * rx, ang.sin() * ry), with_alpha(style.accent, 0.0));
                        }
                        for k in 1..=20u32 {
                            wm.add_triangle(0, k, k + 1);
                        }
                        p.add(egui::Shape::mesh(wm));
                    }
                }
                if lit_t < 1.0 {
                    ui.ctx().request_repaint();
                }
            } else if timed && resp.hovered() {
                p.rect_filled(hover_rect.shrink2(vec2(4.0, 0.0)), 12.0, with_alpha(style.text, 0.05));
            }
            let col = if lit {
                lit_col
            } else if timed {
                let dist = match cur {
                    Some(c) => (i as f32 - c as f32).abs(),
                    None => 0.0,
                };
                with_alpha(rest_col, rest_alpha(dist))
            } else {
                with_alpha(style.text, 0.85)
            };
            p.galley(gpos, galley, col);
            if timed {
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if let Some(ms) = l.jump_ms(i) {
                    let resp = resp.on_hover_text(format!("Jump to {}", fmt_ms(ms as f64)));
                    if resp.clicked() {
                        clicked = Some(i);
                    }
                }
            }
        }
    });
    if !force {
        st.scroll = out.state.clamped_offset().y;
    }
    clicked
}

/// Tests for the layout and the readability of the view across every built-in theme.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::themes;

    fn style_of(t: &themes::BuiltinTheme) -> Style {
        let p = t.palette();
        Style::new(p.get("text"), p.get("subtext"), p.get("accent"), p.get("main"), p.get("card"), 1.0)
    }

    /// The lightest or darkest background the washes and the cover blur can make at one point,
    /// before the veil. A light theme is tested against the darkest cover, a dark theme against
    /// the brightest one.
    fn worst_bg(style: &Style, tint: [Color32; 3]) -> Color32 {
        let mut c = style.base;
        c = if style.light { over(c, Color32::BLACK, BLUR_LIGHT) } else { over(c, Color32::WHITE, BLUR_DARK) };
        for (i, col) in tint.iter().enumerate() {
            let a = if style.light { WASH_LIGHT[i] } else { WASH_DARK[i] };
            c = over(c, wash_color(*col, style), a);
        }
        over(c, style.base, VEIL_TOP)
    }

    #[test]
    fn the_reading_column_is_centred_and_capped() {
        for w in [360.0, 500.0, 900.0, 1440.0, 2700.0, 3440.0] {
            let (x, col_w) = column(w, false);
            assert!(col_w <= COL_MAX + 0.01, "{w}: the column is capped at {COL_MAX}, got {col_w}");
            assert!((x * 2.0 + col_w - w).abs() < 0.05, "{w}: the column is centred");
            assert!(col_w >= 120.0, "{w}: the column has room");
        }
        let (_, small) = column(360.0, true);
        assert!(small >= 300.0, "the small lyrics window keeps its words wide enough");
    }

    #[test]
    fn the_active_line_is_bigger_and_the_rest_smaller() {
        for w in [320.0, 602.0, 760.0, 1400.0] {
            let s = sizes(w, 1.0);
            assert!(s.active >= s.rest * 1.4, "{w}: the active line is clearly larger: {s:?}");
            assert!(s.active <= s.rest * 1.6, "{w}: and not so large that it breaks the calm: {s:?}");
            assert!(s.gap >= 10.0 && s.gap <= 22.0, "{w}: the gap stays calm: {s:?}");
        }
        // A little further away is dimmer, the far lines are quiet but still there.
        assert!(rest_alpha(1.0) > rest_alpha(2.0));
        assert!(rest_alpha(2.0) > rest_alpha(4.0));
        assert!(rest_alpha(50.0) >= 0.38, "far lines stay visible enough to find your place");
        assert!(rest_alpha(0.0) > rest_alpha(1.0), "only the active line is at full strength");
    }

    #[test]
    fn the_words_stay_readable_in_every_theme_and_with_any_cover() {
        let covers = [
            [Color32::WHITE; 3],
            [Color32::BLACK; 3],
            [Color32::from_rgb(255, 0, 0), Color32::from_rgb(255, 255, 255), Color32::from_rgb(0, 255, 0)],
            [Color32::from_rgb(0, 120, 255), Color32::from_rgb(255, 220, 0), Color32::from_rgb(255, 0, 200)],
        ];
        for t in themes::all() {
            let style = style_of(t);
            for cover in covers {
                let bg = worst_bg(&style, cover);
                let active = contrast(style.active_color(), bg);
                assert!(active >= 4.5, "{}: the active line reads ({active:.2}:1) on {cover:?}", t.name);
                let near = over(bg, style.rest_color(), rest_alpha(1.0));
                let near_c = contrast(near, bg);
                assert!(near_c >= 3.0, "{}: the line next to it reads ({near_c:.2}:1) on {cover:?}", t.name);
                let word = contrast(style.word_color(), bg);
                assert!(word >= 4.5, "{}: the sung word reads ({word:.2}:1)", t.name);
            }
        }
    }

    #[test]
    fn the_list_glides_without_jumping_or_overshooting() {
        // A line change in the middle of a glide: the list carries on from where it was, never
        // backwards and never past the new line.
        let mut scroll = 100.0;
        for target in [420.0, 180.0, 500.0] {
            let mut last = scroll;
            for _ in 0..75 {
                scroll = step_toward(scroll, target, 1.0 / 60.0);
                if target > last {
                    assert!(scroll >= last && scroll <= target, "moves forward towards {target}: {last} -> {scroll}");
                } else {
                    assert!(scroll <= last && scroll >= target, "moves back towards {target}: {last} -> {scroll}");
                }
                last = scroll;
            }
            assert!((scroll - target).abs() < 0.5, "reaches the target {target} within a second and a quarter: {scroll}");
        }
        // No time passed: no move, so a frame that arrives twice in a row does not jump.
        assert_eq!(step_toward(100.0, 500.0, 0.0), 100.0);
        // A long frame still moves at most a calm share of the distance.
        let one = step_toward(0.0, 1000.0, 1.0);
        assert!(one > 0.0 && one < 600.0, "one long frame does not snap across the list: {one}");
    }

    #[test]
    fn the_active_line_lands_in_the_middle_of_the_view() {
        let view_h = 600.0;
        let total_h = 2000.0;
        // The first row can centre because the list has room above it.
        let top_pad = 250.0;
        let target = target_offset(top_pad, 0.0, 100.0, view_h, total_h);
        assert_eq!(target, 0.0, "the first line starts in the middle of the view, so the list sits at the top");
        // A row halfway down lands in the middle of the view.
        let target = target_offset(top_pad, 700.0, 100.0, view_h, total_h);
        assert!((top_pad + 700.0 + 50.0 - target - view_h * 0.5).abs() < 0.01, "the row's middle is at the view's middle");
        // The last row can come to the middle too, without scrolling past the end.
        let target = target_offset(top_pad, 1900.0, 100.0, view_h, total_h);
        assert!(target <= total_h - view_h, "the target stays inside the list: {target}");
    }
}
