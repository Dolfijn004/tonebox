//! Original vector chrome for three independently authored Spicetify skins. No DOM, audio capture, network or assets.
use super::*;
use crate::themes::external::{Skin, skin};
use egui::{FontId, Painter};

fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
fn boxat(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn grad(p: &Painter, r: Rect, a: Color32, b: Color32, vertical: bool) {
    let mut m = egui::Mesh::default();
    for (pos, c) in [
        (r.left_top(), a),
        (r.right_top(), if vertical { a } else { b }),
        (r.right_bottom(), b),
        (r.left_bottom(), if vertical { b } else { a }),
    ] {
        m.colored_vertex(pos, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}
fn edge(p: &Painter, r: Rect, hi: Color32, lo: Color32) {
    let k = 1.2;
    p.line_segment([r.left_bottom(), r.left_top()], Stroke::new(k, hi));
    p.line_segment([r.left_top(), r.right_top()], Stroke::new(k, hi));
    p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(k, lo));
    p.line_segment([r.right_bottom(), r.left_bottom()], Stroke::new(k, lo));
}
fn frame(p: &Painter, r: Rect, a: u32, b: u32) {
    p.rect_filled(r, 0, rgb(a));
    edge(p, r, rgb(0xe4e9ef), rgb(0x171820));
    edge(p, r.shrink(2.), rgb(b), rgb(0x383b42));
}
fn bounded(p: &Painter, r: Rect, t: &str, f: FontId, color: u32) {
    p.with_clip_rect(p.clip_rect().intersect(r)).text(
        r.left_center(),
        Align2::LEFT_CENTER,
        t,
        f,
        rgb(color),
    );
}
fn aero_colors(s: Skin) -> (u32, u32, u32) {
    match s {
        Skin::Bliss => (0x0a246a, 0x82b9ee, 0x58abdc),
        Skin::Teal => (0x006868, 0x20b8b0, 0x18b4be),
        _ => (0x000080, 0x1084d0, 0x1e73c8),
    }
}

/// Stationary synthetic pool/hill wallpaper; repaint only if music is playing, visible, and motion allowed.
fn wallpaper(p: &Painter, r: Rect, s: Skin, t: f32) {
    let p = &p.with_clip_rect(p.clip_rect().intersect(r));
    let (_, _, sea) = aero_colors(s);
    grad(
        p,
        r,
        rgb(if s == Skin::Bliss { 0x3f84d1 } else { 0x096897 }),
        rgb(sea),
        true,
    );
    if s == Skin::Bliss {
        for (off, col) in [(0.56, 0x73ad43), (0.80, 0x458f52)] {
            let mut pts = vec![r.left_bottom()];
            for i in 0..=48 {
                let x = i as f32 / 48.;
                pts.push(pos2(
                    r.left() + x * r.width(),
                    r.top() + r.height() * (off + 0.12 * (x * 6. + off * 5.).sin()),
                ));
            }
            pts.push(r.right_bottom());
            for pair in pts[1..pts.len() - 1].windows(2) {
                let a = pair[0];
                let b = pair[1];
                p.add(egui::Shape::convex_polygon(
                    vec![a, b, pos2(b.x, r.bottom()), pos2(a.x, r.bottom())],
                    rgb(col),
                    Stroke::NONE,
                ));
            }
        }
        let sun = pos2(r.right() - r.width() * 0.13, r.top() + r.height() * 0.25);
        p.circle_filled(sun, 9., rgb(0xffe6a3));
        return;
    }
    // A small original, seamless water texture. F2-F1 Voronoi edges under two
    // periodic warps form refracted light ribbons. Compute once, not every frame.
    let key = egui::Id::unique(("external-water-tile", s == Skin::Teal));
    let tex = if let Some(h) = p.ctx().data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        h
    } else {
        let n = 128usize;
        let mut pixels = Vec::with_capacity(n * n);
        let tau = std::f32::consts::TAU;
        let jelly = |ix: i32, iy: i32, seed: u32| {
            let mut k = (ix.rem_euclid(5) as u32 + 19 * (iy.rem_euclid(5) as u32))
                .wrapping_mul(0x9e3779b9)
                ^ seed;
            k ^= k >> 16;
            k = k.wrapping_mul(0x85ebca6b);
            k ^= k >> 13;
            (k & 65535) as f32 / 65535.
        };
        for y in 0..n {
            for x in 0..n {
                let u = x as f32 / n as f32;
                let v = y as f32 / n as f32;
                let xx = u * 5. + 0.26 * (tau * v).sin() + 0.13 * (tau * (3. * v - u)).cos();
                let yy = v * 5. + 0.31 * (tau * (v + u)).cos() + 0.095 * (tau * (4. * u + v)).sin();
                let a = xx.floor() as i32;
                let b = yy.floor() as i32;
                let (mut near, mut second) = (f32::MAX, f32::MAX);
                for j in -1..=1 {
                    for i in -1..=1 {
                        let gx = a + i;
                        let gy = b + j;
                        let dx = gx as f32 + 0.12 + 0.76 * jelly(gx, gy, 17) - xx;
                        let dy = gy as f32 + 0.12 + 0.76 * jelly(gx, gy, 29) - yy;
                        let d = dx * dx + dy * dy;
                        if d < near {
                            second = near;
                            near = d;
                        } else if d < second {
                            second = d;
                        }
                    }
                }
                let edge = (second.sqrt() - near.sqrt()).abs();
                let ribbon = (-edge * 22.).exp();
                let halo = (-edge * 6.).exp();
                let wave = (tau * (u * 2. + v)).sin() * (tau * (v * 2. - u)).sin() * 0.14 + 0.27;
                let base = mix(
                    rgb(if s == Skin::Teal { 0x056c7d } else { 0x064989 }),
                    rgb(if s == Skin::Teal { 0x23aabe } else { 0x1d94c3 }),
                    (wave + halo * 0.52).clamp(0., 1.),
                );
                pixels.push(mix(base, rgb(0xa6f4f3), (ribbon * 0.86).clamp(0., 1.)));
            }
        }
        let handle = p.ctx().load_texture(
            format!("tonebox-native-pool-{}", s == Skin::Teal),
            egui::ColorImage::new([n, n], pixels),
            egui::TextureOptions::LINEAR,
        );
        p.ctx().data_mut(|d| d.insert_temp(key, handle.clone()));
        handle
    };
    let cell = if r.height() > 100. { 180. } else { 105. };
    let phase = (t * 1.1) % cell;
    let mut yy = r.top() - cell + phase * 0.35;
    while yy < r.bottom() {
        let mut xx = r.left() - cell + phase;
        while xx < r.right() {
            p.image(
                tex.id(),
                boxat(xx, yy, cell, cell),
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                Color32::WHITE,
            );
            xx += cell;
        }
        yy += cell;
    }
    for i in 0..3 {
        let f = i as f32;
        let x = (0.23 + f * 0.31 + (t * 0.06 + f).sin() * 0.035).clamp(0.13, 0.9);
        let c = pos2(
            r.left() + r.width() * x,
            r.top() + r.height() * (0.39 + 0.30 * (f * 2.9 + t * 0.12).sin()),
        );
        let a = rgb(if i == 1 { 0xf6c84c } else { 0xff853a });
        p.add(egui::Shape::convex_polygon(
            vec![c + vec2(-7., 0.), c + vec2(-14., -5.), c + vec2(-14., 5.)],
            a,
            Stroke::NONE,
        ));
        p.add(egui::Shape::ellipse_filled(c, vec2(8., 3.7), a));
        p.circle_filled(c + vec2(5., -0.8), 0.9, rgb(0x30262b));
    }
    let d = pos2(r.right() - 26., r.bottom() - 10.);
    p.add(egui::Shape::ellipse_filled(d, vec2(8., 4.), rgb(0xffdb40)));
    p.circle_filled(d + vec2(5., -4.), 3.8, rgb(0xffe656));
    p.circle_filled(d + vec2(7., -4.8), 0.8, rgb(0x322c34));
    p.line_segment(
        [d + vec2(8., -3.), d + vec2(11., -2.5)],
        Stroke::new(2., rgb(0xe48b2e)),
    );
}
/// New phosphor-matrix rolling ridges; explicitly an OEL illustration, not audio analysis or a Pioneer clip.
fn oel(p: &Painter, r: Rect, t: f32) {
    let p = &p.with_clip_rect(p.clip_rect().intersect(r));
    p.rect_filled(r, 1, rgb(0x011323));
    let cols = (r.width() / 3.).clamp(4., 118.) as usize;
    let rows = (r.height() / 3.).clamp(4., 24.) as usize;
    for col in 0..cols {
        let x = col as f32 / (cols - 1) as f32;
        let ridge =
            (0.43 + (10. * x + t * 0.15).sin() * 0.17 + ((x * 24. - t * 0.09).sin() * 0.09))
                .clamp(0.10, 0.85);
        for row in 0..rows {
            let y = row as f32 / (rows - 1) as f32;
            let c = if (y - ridge).abs() < 0.06 {
                0x8df5ff
            } else if y > ridge && ((row + col / 3) % 4 == 0) {
                0x1d94b3
            } else if row % 3 == 0 {
                0x15344a
            } else {
                0x082432
            };
            p.rect_filled(
                boxat(
                    r.left() + x * (r.width() - 2.),
                    r.top() + y * (r.height() - 1.6),
                    2.,
                    1.4,
                ),
                0,
                rgb(c),
            );
        }
    }
}
const SEGS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
fn digital(p: &Painter, r: Rect, ms: f64, col: u32) {
    let sec = (ms.max(0.) / 1000.) as u32;
    let clock = format!("{:02}:{:02}", (sec / 60).min(99), sec % 60);
    let sz = (r.width() / 6.1).min(r.height() / 1.85).min(16.);
    let mut x = r.left();
    let y = r.center().y - sz * 0.81;
    for ch in clock.bytes() {
        if ch == b':' {
            for dy in [0.55, 1.08] {
                p.circle_filled(pos2(x + sz * 0.18, y + sz * dy), 1.25, rgb(col));
            }
            x += sz * 0.48;
            continue;
        }
        let mask = SEGS[(ch - b'0') as usize];
        for (i, (a, b, c, d)) in [
            (0.15, 0., 0.87, 0.),
            (1., 0.12, 1., 0.73),
            (1., 0.92, 1., 1.51),
            (0.85, 1.64, 0.14, 1.64),
            (0., 1.5, 0., 0.92),
            (0., 0.72, 0., 0.12),
            (0.15, 0.82, 0.86, 0.82),
        ]
        .into_iter()
        .enumerate()
        {
            p.line_segment(
                [pos2(x + a * sz, y + b * sz), pos2(x + c * sz, y + d * sz)],
                Stroke::new(
                    (sz * 0.145).max(1.3),
                    if mask & (1 << i) != 0 {
                        rgb(col)
                    } else {
                        rgb(0x10281a)
                    },
                ),
            );
        }
        x += sz * 1.3;
    }
}
fn hit(ui: &mut Ui, r: Rect, id: &str, label: &str, on: bool) -> egui::Response {
    let response = ui.interact(
        r,
        ui.scope_id().with(("external", id)),
        if on { Sense::click() } else { Sense::hover() },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, label));
    response.on_hover_text(label)
}
fn keycap(ui: &mut Ui, r: Rect, id: &str, label: &str, icon: Icon, on: bool, skin: Skin) -> bool {
    let res = hit(ui, r, id, label, on);
    let p = ui.painter();
    let hot = on && (res.hovered() || res.has_focus());
    let face = if skin == Skin::Amp {
        0xaaaab3
    } else {
        0xb3b7be
    };
    if skin.aero() && matches!(icon, Icon::Play | Icon::Pause) {
        let c = r.center();
        let radius = (r.height().min(r.width()) / 2. - 1.).max(4.);
        p.circle_filled(c, radius, rgb(0x0a4b67));
        for i in (0..10).rev() {
            p.circle_filled(
                c + vec2(0., radius * 0.09),
                radius * (0.22 + 0.073 * i as f32),
                mix(rgb(0x54dced), rgb(0x075678), i as f32 / 9.),
            );
        }
        p.add(egui::Shape::ellipse_filled(
            c - vec2(0., radius * 0.38),
            vec2(radius * 0.68, radius * 0.30),
            Color32::from_white_alpha(115),
        ));
        p.circle_stroke(
            c,
            radius,
            Stroke::new(1.5, rgb(if hot { 0xfef5a5 } else { 0x9de8f6 })),
        );
        icons::paint(
            p,
            Rect::from_center_size(c, Vec2::splat(radius)),
            icon,
            rgb(if on { 0xd5ff60 } else { 0x94a8a2 }),
        );
    } else {
        grad(
            p,
            r,
            rgb(if hot { 0xfdf6d6 } else { 0xe0e1e6 }),
            rgb(face),
            true,
        );
        edge(
            p,
            r,
            rgb(if hot { 0xffd678 } else { 0xf7fbfc }),
            rgb(0x343a40),
        );
        icons::paint(
            p,
            r.shrink(r.height().min(r.width()) * 0.28),
            icon,
            rgb(if on { 0x102234 } else { 0x737880 }),
        );
    }
    res.clicked() && on
}
fn action(ui: &mut Ui, r: Rect, id: &str, label: &str, tip: &str, skin: Skin) -> egui::Response {
    let res = hit(ui, r, id, tip, true);
    let hot = res.hovered() || res.has_focus();
    let p = ui.painter();
    let bg = if skin == Skin::Vfd {
        (0x293848, 0x0c1522)
    } else {
        (0xe6e6e9, 0xaaaaae)
    };
    grad(p, r, rgb(bg.0), rgb(bg.1), true);
    edge(
        p,
        r,
        rgb(if hot { 0xffce65 } else { 0xf1f4f8 }),
        rgb(0x333943),
    );
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        label,
        mono(11.),
        rgb(if skin == Skin::Vfd {
            0x99effa
        } else {
            0x0d1523
        }),
    );
    res
}
fn rail(
    ui: &mut Ui,
    r: Rect,
    id: &str,
    label: &str,
    val: f64,
    on: bool,
    color: u32,
) -> Option<f64> {
    let id = ui.scope_id().with(("external-rail", id));
    let res = ui.interact(
        r,
        id,
        if on {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    res.widget_info(|| egui::WidgetInfo::slider(on, val, label));
    let f = if on && (res.is_pointer_button_down_on() || res.drag_stopped() || res.clicked()) {
        res.interact_pointer_pos()
            .map(|pos| ((pos.x - r.left()) / r.width()).clamp(0., 1.) as f64)
    } else {
        None
    };
    let knob = (f.unwrap_or(val)).clamp(0., 1.) as f32;
    let track = boxat(r.left(), r.center().y - 3., r.width(), 6.);
    ui.painter().rect_filled(track, 1, rgb(0x15232a));
    edge(ui.painter(), track, rgb(0x363c47), rgb(0x88939c));
    if knob > 0. {
        ui.painter().rect_filled(
            boxat(
                track.left() + 1.,
                track.top() + 1.,
                ((track.width() - 2.) * knob).max(0.),
                4.,
            ),
            1,
            rgb(color),
        );
    }
    ui.painter().rect_filled(
        Rect::from_center_size(
            pos2(track.left() + knob * track.width(), track.center().y),
            vec2(5., 10.),
        ),
        1,
        rgb(if res.has_focus() { 0xffcf5a } else { 0xe2e6e9 }),
    );
    let key = if on && res.has_focus() {
        ui.input(|i| {
            if i.key_pressed(Key::ArrowLeft) {
                Some(-0.02)
            } else if i.key_pressed(Key::ArrowRight) {
                Some(0.02)
            } else {
                None
            }
        })
    } else {
        None
    };
    let done = res.clicked() || res.drag_stopped();
    res.on_hover_text(label);
    key.map(|d| (val + d).clamp(0., 1.))
        .or(if done { f } else { None })
}
fn knob(ui: &mut Ui, r: Rect, val: f64, on: bool) -> Option<f64> {
    let id = ui.scope_id().with("external-volume-dial");
    let res = ui.interact(
        r,
        id,
        if on {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    res.widget_info(|| egui::WidgetInfo::slider(on, val, "Volume dial"));
    let c = r.center();
    let radius = (r.width().min(r.height()) / 2. - 3.).max(5.);
    let origin = ui
        .ctx()
        .data_mut(|d| *d.get_temp_mut_or_insert_with(id.with("origin"), || val));
    if res.drag_started() {
        ui.ctx().data_mut(|d| d.insert_temp(id.with("origin"), val));
    }
    let v = if let Some(delta) = res.total_drag_delta() {
        let n = (origin - delta.y as f64 / 115.).clamp(0., 1.);
        ui.ctx().data_mut(|d| d.insert_temp(id.with("pending"), n));
        n
    } else if res.drag_stopped() {
        ui.ctx()
            .data(|d| d.get_temp::<f64>(id.with("pending")))
            .unwrap_or(val)
    } else {
        val
    };
    let p = ui.painter();
    p.circle_filled(c, radius + 2., rgb(0x474e57));
    p.circle_stroke(
        c,
        radius + 1.,
        Stroke::new(2., rgb(if res.has_focus() { 0xffcb50 } else { 0x47d7f0 })),
    );
    for i in (1..=16).rev() {
        let f = i as f32 / 16.;
        p.circle_filled(
            c + vec2(-radius * 0.13 * (1. - f), -radius * 0.2 * (1. - f)),
            radius * f,
            mix(rgb(0xf1f0eb), rgb(0x69767e), f),
        );
    }
    let angle = 2.3 + v as f32 * 4.82;
    let dir = vec2(angle.cos(), angle.sin());
    p.line_segment(
        [c + dir * radius * 0.56, c + dir * radius * 0.9],
        Stroke::new(2.4, rgb(0x172b32)),
    );
    let keys = if on && res.has_focus() {
        ui.input(|i| {
            if i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowLeft) {
                Some(-0.05)
            } else if i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowRight) {
                Some(0.05)
            } else {
                None
            }
        })
    } else {
        None
    };
    let released = res.drag_stopped();
    res.on_hover_text(format!(
        "Volume {}% · drag up/down or use arrow keys",
        (v * 100.).round()
    ));
    keys.map(|n| (val + n).clamp(0., 1.))
        .or(if released { Some(v) } else { None })
}

impl TonApp {
    fn ext_skin(&self) -> Option<Skin> {
        self.active_builtin().and_then(|b| skin(b.name))
    }
    pub(super) fn external_height(&self) -> Option<f32> {
        self.ext_skin().map(|s| if s.aero() { 83. } else { 98. })
    }
    pub(super) fn external_backdrop(&self, ui: &Ui, r: Rect) {
        if let Some(s) = self.ext_skin()
            && s.aero()
        {
            wallpaper(ui.painter(), r, s, 0.);
        }
    }
    pub(super) fn external_panel(
        &mut self,
        ui: &mut Ui,
        label: &str,
        draw: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let Some(s) = self.ext_skin() else {
            draw(self, ui);
            return;
        };
        let r = ui.available_rect_before_wrap();
        if r.width() < 105. || r.height() < 90. {
            draw(self, ui);
            return;
        }
        let header = if s.aero() { 24. } else { 18. };
        let hr = boxat(r.left(), r.top(), r.width(), header);
        let p = ui.painter();
        match s {
            Skin::Amp => {
                frame(p, hr, 0x353544, 0x686877);
                let tag = format!("  {}  ", label.to_ascii_uppercase());
                let gal = p.layout_no_wrap(tag, mono(10.), rgb(0xf4eee8));
                let c = hr.center();
                for n in 0..4 {
                    let y = c.y - 4. + n as f32 * 2.;
                    p.line_segment(
                        [
                            pos2(hr.left() + 7., y),
                            pos2(c.x - gal.size().x / 2. - 2., y),
                        ],
                        Stroke::new(0.9, rgb(0xbfb774)),
                    );
                    p.line_segment(
                        [
                            pos2(c.x + gal.size().x / 2. + 2., y),
                            pos2(hr.right() - 7., y),
                        ],
                        Stroke::new(0.9, rgb(0xbfb774)),
                    );
                }
                p.galley(c - gal.size() * 0.5, gal, rgb(0xf4eee8));
            }
            Skin::Vfd => {
                grad(p, hr, rgb(0xe4e7e8), rgb(0x677079), true);
                p.text(
                    hr.left_center() + vec2(12., 0.),
                    Align2::LEFT_CENTER,
                    label.to_ascii_uppercase(),
                    mono(10.),
                    rgb(0x142232),
                );
                for x in [hr.right() - 12., hr.right() - 19., hr.right() - 26.] {
                    p.line_segment(
                        [pos2(x, hr.top() + 4.), pos2(x - 3., hr.bottom() - 4.)],
                        Stroke::new(1.2, rgb(0x4c5860)),
                    );
                }
            }
            _ => {
                let (a, b, _) = aero_colors(s);
                frame(p, hr, 0xc0c0c0, 0xe6e6e6);
                grad(p, hr.shrink(2.), rgb(a), rgb(b), false);
                p.text(
                    hr.left_center() + vec2(10., 0.),
                    Align2::LEFT_CENTER,
                    label,
                    bold(13.),
                    Color32::WHITE,
                );
                p.rect_stroke(
                    hr.shrink(1.),
                    0,
                    Stroke::new(0.8, rgb(0x999999)),
                    StrokeKind::Inside,
                );
            }
        }
        let body = Rect::from_min_max(pos2(r.left() + 2., hr.bottom() + 1.), r.max - vec2(2., 2.));
        ui.scope_builder(UiBuilder::new().max_rect(body), |child| {
            child.shrink_clip_rect(body);
            draw(self, child);
        });
    }
    fn ext_transport_buttons(&mut self, ui: &mut Ui, r: Rect, s: Skin) {
        let enabled = self.conn == Conn::Connected && self.have_state && !self.state.ad;
        let w = (r.width() - 6.) / 3.;
        for (i, (icon, id, label, allowed)) in [
            (Icon::Prev, "prev", "Previous track", self.state.can_prev),
            (
                if self.state.playing {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                "toggle",
                if self.state.playing { "Pause" } else { "Play" },
                true,
            ),
            (Icon::Next, "next", "Next track", self.state.can_next),
        ]
        .into_iter()
        .enumerate()
        {
            if keycap(
                ui,
                boxat(r.left() + i as f32 * (w + 3.), r.top(), w, r.height()),
                id,
                label,
                icon,
                enabled && allowed,
                s,
            ) {
                if id == "toggle" {
                    let current = self.progress_ms();
                    self.state.pos = current;
                    self.state.playing = !self.state.playing;
                    self.state_at = Instant::now();
                }
                self.control(id, json!(null));
            }
        }
    }
    fn ext_seek(&mut self, ui: &mut Ui, r: Rect, col: u32) {
        let d = self.state.dur;
        let on = self.conn == Conn::Connected
            && self.have_state
            && !self.state.ad
            && self.state.can_seek
            && d.is_finite()
            && d > 0.;
        let f = if d > 0. { self.progress_ms() / d } else { 0. };
        if let Some(v) = rail(ui, r, "seek", "Seek in this track", f, on, col) {
            let ms = (v * d).round();
            self.state.pos = ms;
            self.state_at = Instant::now();
            self.control("seek", json!(ms as i64));
        }
    }
    fn ext_vol(&mut self, ui: &mut Ui, r: Rect, dial: bool, col: u32) {
        let on = self.conn == Conn::Connected && self.have_state;
        let v = if dial {
            knob(ui, r, self.state.vol, on)
        } else {
            rail(ui, r, "vol", "Volume", self.state.vol, on, col)
        };
        if let Some(v) = v {
            self.state.vol = v;
            self.control("volume", json!(v));
        }
    }
    /// Returns false for ads, small surfaces or a different theme, leaving the full stock bar intact.
    pub(super) fn external_player(&mut self, ui: &mut Ui) -> bool {
        let Some(s) = self.ext_skin() else {
            return false;
        };
        let r = ui.max_rect().shrink(2.);
        if r.width() < 715. || r.height() < 65. || self.state.ad {
            return false;
        }
        let p = ui.painter().clone();
        let now = self.progress_ms();
        let title = if self.have_state {
            self.state.name.clone()
        } else {
            "Nothing playing".into()
        };
        let artist = artists_line(&self.state);
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let h = r.height();
        let muted_motion = self.less_motion
            || !self.state.playing
            || self.state.buffering
            || ui.ctx().input(|i| i.viewport().minimized.unwrap_or(false));
        let time = if muted_motion {
            0.
        } else {
            ui.ctx().input(|i| i.time) as f32
        };
        let more = boxat(r.right() - 100., r.top() + 7., 92., 23.);
        match s {
            Skin::Amp => {
                frame(&p, r, 0x343442, 0x5d5d70);
                let led = boxat(x + 9., y + 7., 119., h - 14.);
                p.rect_filled(led, 0, rgb(0x030800));
                edge(&p, led, rgb(0x0e0e14), rgb(0x818397));
                p.text(
                    led.left_top() + vec2(7., 4.),
                    Align2::LEFT_TOP,
                    if self.state.playing {
                        "PLAY  /  ELAPSED"
                    } else {
                        "TIME  /  ELAPSED"
                    },
                    mono(9.),
                    rgb(0x79c247),
                );
                digital(&p, led.shrink2(vec2(8., 6.)), now, 0x72ff36);
                p.text(
                    led.left_bottom() + vec2(7., -4.),
                    Align2::LEFT_BOTTOM,
                    "STEREO   TONEBOX",
                    mono(9.),
                    rgb(0x8cad70),
                );
                let track = boxat(led.right() + 8., y + 8., w - 248., 24.);
                p.rect_filled(track, 0, rgb(0x030801));
                edge(&p, track, rgb(0x13131b), rgb(0x8e8d9f));
                let disp = if artist.is_empty() {
                    title.clone()
                } else {
                    format!("{artist}   •   {title}")
                };
                let pr = track.shrink2(vec2(7., 1.));
                let gal = p.layout_no_wrap(disp, mono(15.), rgb(0x69fc37));
                let shift = if gal.size().x > pr.width() && !muted_motion {
                    let span = (gal.size().x - pr.width() + 12.).max(1.);
                    let phase = (time * 21.) % (span * 2. + 90.);
                    (span - (phase - span - 45.).abs()).clamp(0., span)
                } else {
                    0.
                };
                p.with_clip_rect(p.clip_rect().intersect(pr)).galley(
                    pr.left_center() - vec2(shift, gal.size().y * 0.5),
                    gal,
                    rgb(0x69fc37),
                );
                let controls = boxat(track.left(), y + 38., 117., (h - 46.).min(34.));
                self.ext_transport_buttons(ui, controls, s);
                let sx = controls.right() + 15.;
                let vw = 132.;
                let right = r.right() - 11.;
                let sw = right - vw - 30. - sx;
                p.text(
                    pos2(sx, y + 39.),
                    Align2::LEFT_TOP,
                    "POSITION",
                    mono(9.),
                    rgb(0xd0cbb2),
                );
                self.ext_seek(ui, boxat(sx, y + 49., sw, 23.), 0x7ef233);
                let vx = right - vw;
                p.text(
                    pos2(vx, y + 39.),
                    Align2::LEFT_TOP,
                    "OUTPUT VOLUME",
                    mono(9.),
                    rgb(0xd0cbb2),
                );
                self.ext_vol(ui, boxat(vx, y + 49., vw, 23.), false, 0xf2a738);
            }
            Skin::Vfd => {
                grad(&p, r, rgb(0xe2e4e6), rgb(0x626970), true);
                edge(&p, r, rgb(0xf1f2f3), rgb(0x222733));
                let kr = boxat(x + 9., y + 5., 68., h - 22.);
                self.ext_vol(ui, kr, true, 0x38def1);
                p.text(
                    pos2(kr.center().x, r.bottom() - 5.),
                    Align2::CENTER_BOTTOM,
                    "VOL",
                    mono(10.),
                    rgb(0x152635),
                );
                let dx = x + 87.;
                let dw = w - 87. - 129.;
                let face = boxat(dx, y + 6., dw, h - 14.);
                p.rect_filled(face, 2, rgb(0x02111c));
                edge(&p, face, rgb(0x232e36), rgb(0xcfd8dd));
                let landscape = boxat(
                    face.left() + 5.,
                    face.top() + 5.,
                    (dw * 0.30).min(260.),
                    face.height() - 10.,
                );
                oel(&p, landscape, time);
                if !muted_motion {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
                let tx = landscape.right() + 10.;
                let usable = face.right() - tx - 9.;
                p.text(
                    pos2(tx, face.top() + 6.),
                    Align2::LEFT_TOP,
                    "OEL DISPLAY    /    DIGITAL MEDIA",
                    mono(9.),
                    rgb(0x61b8c5),
                );
                bounded(
                    &p,
                    boxat(tx, face.top() + 17., usable - 74., 24.),
                    &title,
                    mono(17.),
                    0x93f6ff,
                );
                bounded(
                    &p,
                    boxat(tx, face.top() + 40., usable - 66., 15.),
                    &artist,
                    mono(11.),
                    0x63c1cf,
                );
                digital(
                    &p,
                    boxat(face.right() - 75., face.top() + 16., 68., 25.),
                    now,
                    0x4adced,
                );
                self.ext_seek(ui, boxat(tx, face.bottom() - 21., usable, 18.), 0x37c7e0);
                self.ext_transport_buttons(
                    ui,
                    boxat(r.right() - 115., y + 40., 106., (h - 49.).min(36.)),
                    s,
                );
            }
            _ => {
                frame(&p, r, 0xc0c0c0, 0xececec);
                let wall = boxat(x + 5., y + 4., w - 10., (h * 0.42).clamp(24., 38.));
                wallpaper(&p, wall, s, time);
                let cy = (wall.bottom() + r.bottom()) * 0.5;
                let start = boxat(x + 7., cy - 15., 75., 30.);
                let sr = action(ui, start, "start", "Start", "Open desktop Start menu", s);
                egui::Popup::menu(&sr).show(|ui| {
                    ui.set_min_width(148.);
                    ui.strong("ToneBox Desktop");
                    ui.separator();
                    for (label, route) in [
                        ("Home", Route::Home),
                        ("Liked Songs", Route::Open(LIKED.into())),
                        ("Theme settings", Route::Spicetify),
                        ("Customize", Route::Customize),
                    ] {
                        if ui.button(label).clicked() {
                            self.go(route);
                            ui.close();
                        }
                    }
                });
                let buttons = boxat(start.right() + 8., cy - 17., 119., 34.);
                self.ext_transport_buttons(ui, buttons, s);
                let tx = buttons.right() + 10.;
                let clock = boxat(r.right() - 74., cy - 13., 65., 26.);
                edge(&p, clock, rgb(0x7d7e82), Color32::WHITE);
                let seconds = SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                p.text(
                    clock.center(),
                    Align2::CENTER_CENTER,
                    format!("{:02}:{:02} Z", (seconds / 3600) % 24, (seconds / 60) % 60),
                    mono(11.),
                    rgb(0x1b2532),
                );
                ui.interact(
                    clock,
                    ui.scope_id().with("external-tray-clock"),
                    Sense::hover(),
                )
                .on_hover_text("Desktop clock (UTC)");
                let vr = boxat(clock.left() - 94., cy - 12., 80., 24.);
                let tw = ((vr.left() - tx) * 0.46).max(85.);
                bounded(
                    &p,
                    boxat(tx, cy - 15., tw, 17.),
                    &title,
                    bold(13.),
                    0x101a22,
                );
                bounded(
                    &p,
                    boxat(tx, cy + 3., tw, 13.),
                    &artist,
                    regular(11.),
                    0x39464d,
                );
                self.ext_seek(
                    ui,
                    boxat(
                        tx + tw + 6.,
                        cy - 12.,
                        (vr.left() - tx - tw - 25.).max(45.),
                        24.,
                    ),
                    0x006a95,
                );
                self.ext_vol(ui, vr, false, 0x246676);
                if !muted_motion {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                }
            }
        }
        // Every control still has a route to the original full bar (device selection, likes, shuffle, lyrics and shortcuts).
        let id = ui.scope_id().with("external-full-controls");
        let btn = action(
            ui,
            more,
            "advanced",
            "Controls…",
            "Open all player controls",
            s,
        );
        let mut open = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if btn.clicked() {
            open = !open;
        }
        if open {
            let ctx = ui.ctx().clone();
            egui::Window::new("All player controls")
                .id(id.with("window"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .default_pos(pos2(r.left() + 7., (r.top() - 119.).max(0.)))
                .show(&ctx, |ui| {
                    let (rr, _) = ui.allocate_exact_size(
                        vec2((r.width() - 30.).max(400.), 73.),
                        Sense::hover(),
                    );
                    ui.scope_builder(UiBuilder::new().max_rect(rr), |ui| self.player_bar(ui));
                });
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                open = false;
            }
        }
        ui.ctx().data_mut(|d| d.insert_temp(id, open));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, RawInput};
    fn app(ctx: &egui::Context, name: &str) -> std::mem::ManuallyDrop<TonApp> {
        let mut a = std::mem::ManuallyDrop::new(TonApp::test_app(ctx));
        a.settings.builtin = name.into();
        a.have_state = true;
        a.conn = Conn::Connected;
        a.state = PlayerState {
            name: "Fictional track".into(),
            dur: 200000.,
            pos: 50000.,
            vol: 0.5,
            can_seek: true,
            can_prev: true,
            can_next: true,
            ..Default::default()
        };
        let mut f = egui::FontDefinitions::default();
        let b = f.families[&egui::FontFamily::Proportional].clone();
        f.families.insert(egui::FontFamily::Name("bold".into()), b);
        ctx.set_fonts(f);
        a
    }
    fn frame(a: &mut TonApp, ctx: &egui::Context, events: Vec<Event>, t: f64, w: f32) -> bool {
        let mut custom = false;
        let raw = RawInput {
            screen_rect: Some(boxat(0., 0., w, 95.)),
            time: Some(t),
            events,
            ..Default::default()
        };
        let _ = ctx.run_ui(raw, |ui| {
            custom = a.external_player(ui);
        });
        custom
    }
    fn click(a: &mut TonApp, ctx: &egui::Context, pt: Pos2, time: &mut f64) {
        for down in [true, false] {
            *time += 0.1;
            frame(
                a,
                ctx,
                vec![
                    Event::PointerMoved(pt),
                    Event::PointerButton {
                        pos: pt,
                        button: PointerButton::Primary,
                        pressed: down,
                        modifiers: Default::default(),
                    },
                ],
                *time,
                1000.,
            );
        }
    }
    #[test]
    fn external_transport_and_fallback() {
        for (name, play) in [
            (crate::themes::external::WINAMP, pos2(196., 55.)),
            (crate::themes::external::PIONEER, pos2(939., 56.)),
            (crate::themes::external::AERO, pos2(153., 68.)),
        ] {
            let ctx = egui::Context::default();
            let mut a = app(&ctx, name);
            let mut t = 0.1;
            assert!(frame(&mut a, &ctx, vec![], t, 1000.));
            frame(&mut a, &ctx, vec![], t + 0.01, 1000.);
            click(&mut a, &ctx, play, &mut t);
            assert!(a.state.playing, "play button: {name}");
            click(&mut a, &ctx, play, &mut t);
            assert!(!a.state.playing, "pause button: {name}");
            a.state.ad = true;
            assert!(
                !frame(&mut a, &ctx, vec![], t + 0.1, 1000.),
                "advertisements must keep the original player"
            );
            a.state.ad = false;
            assert!(
                !frame(&mut a, &ctx, vec![], t + 0.2, 640.),
                "compact fallback must remain usable"
            );
        }
    }
    #[test]
    fn external_seek_guard_and_full_controls() {
        let ctx = egui::Context::default();
        let mut a = app(&ctx, crate::themes::external::WINAMP);
        let mut t = 0.2;
        frame(&mut a, &ctx, vec![], t, 1000.);
        frame(&mut a, &ctx, vec![], t + 0.01, 1000.);
        click(&mut a, &ctx, pos2(690., 60.), &mut t);
        assert!(a.state.pos > 100000., "scrub updates real state");
        let prev = a.state.pos;
        a.state.can_seek = false;
        click(&mut a, &ctx, pos2(370., 60.), &mut t);
        assert_eq!(a.state.pos, prev);
        click(&mut a, &ctx, pos2(943., 20.), &mut t);
        let mut opened = false;
        let _ = ctx.run_ui(
            RawInput {
                screen_rect: Some(boxat(0., 0., 1000., 95.)),
                time: Some(t + 0.1),
                ..Default::default()
            },
            |ui| {
                opened = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>(ui.scope_id().with("external-full-controls")))
                    .unwrap_or(false);
            },
        );
        assert!(opened, "full controls open");
    }

    #[test]
    fn external_dial_and_start_menu() {
        let ctx = egui::Context::default();
        let mut a = app(&ctx, crate::themes::external::PIONEER);
        let mut t = 0.1;
        frame(&mut a, &ctx, vec![], t, 1000.);
        frame(&mut a, &ctx, vec![], 0.12, 1000.);
        let from = pos2(45., 61.);
        let end = pos2(45., 32.);
        for e in [
            vec![
                Event::PointerMoved(from),
                Event::PointerButton {
                    pos: from,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
            vec![Event::PointerMoved(end)],
            vec![Event::PointerMoved(end)],
            vec![Event::PointerButton {
                pos: end,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        ] {
            t += 0.1;
            frame(&mut a, &ctx, e, t, 1000.);
        }
        assert!(
            a.state.vol > 0.6 && a.state.vol < 0.9,
            "dragging the real output dial sets volume, got {}",
            a.state.vol
        );
        a.settings.builtin = crate::themes::external::AERO.into();
        frame(&mut a, &ctx, vec![], t + 0.01, 1000.);
        click(&mut a, &ctx, pos2(42., 68.), &mut t);
        assert!(
            egui::Popup::is_any_open(&ctx),
            "Aero Start is an actual popup"
        );
    }
}
