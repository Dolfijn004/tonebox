//! Native collection views; normal library, account permissions, track menu and player remain authoritative.
use super::*;
use crate::themes::extras_visual::{MIRAGE, RETROGRADE, RHYTHIA};

fn glass(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut m = egui::Mesh::default();
    for (q, c) in [
        (r.left_top(), top),
        (r.right_top(), top),
        (r.right_bottom(), bottom),
        (r.left_bottom(), bottom),
    ] {
        m.colored_vertex(q, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}
fn clip_text(p: &egui::Painter, r: Rect, y: f32, s: &str, f: egui::FontId, c: Color32) {
    if r.width() > 4. {
        text_clip(
            p,
            pos2(r.left(), y),
            Align2::LEFT_CENTER,
            s,
            f,
            c,
            r.width(),
        );
    }
}
fn artists(t: &Track) -> String {
    t.artists
        .iter()
        .map(|x| x.name.as_str())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}
fn move_cursor(i: usize, count: usize, delta: isize) -> usize {
    i.saturating_add_signed(delta).min(count.saturating_sub(1))
}
fn segment(p: &egui::Painter, r: Rect, a: (f32, f32), b: (f32, f32), s: Stroke) {
    let pt = |(x, y): (f32, f32)| pos2(r.left() + x * r.width(), r.top() + y * r.height());
    p.line_segment([pt(a), pt(b)], s);
}

impl TonApp {
    /// The chosen skin is immediately visible on Home too. Only use data already fetched by
    /// the host: a different theme must never make hidden library requests on its own.
    pub(super) fn extra_home(&mut self, ui: &mut Ui) {
        match self.settings.builtin.as_str() {
            MIRAGE => self.mirage_stage(ui, None, false),
            RHYTHIA => {
                // Moving the cached Vec out and back avoids cloning thousands of tracks every
                // frame just to show three. No callbacks poll or replace the cache inside the wheel.
                if let Some(PageData::Ready(slot)) = self.pages.get_mut(LIKED) {
                    let liked = std::mem::take(slot);
                    self.rhythia_wheel(ui, &liked);
                    if let Some(PageData::Ready(slot)) = self.pages.get_mut(LIKED) {
                        *slot = liked;
                    }
                } else {
                    let (r, hit) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 64.), Sense::click());
                    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                    let bg = self.c("main");
                    let gold = self.c("accent");
                    glass(
                        &p,
                        r,
                        bg,
                        mix(bg, gold, if hit.hovered() { 0.31 } else { 0.20 }),
                    );
                    let inner = r.shrink(8.);
                    clip_text(&p, inner, r.top() + 16., "SONG SELECT", mono(11.), gold);
                    clip_text(
                        &p,
                        inner,
                        r.bottom() - 18.,
                        "Open Liked Songs to browse the wheel",
                        bold(16.),
                        self.c("text"),
                    );
                    if hit.on_hover_text("Open your Liked Songs").clicked() {
                        self.go(Route::Open(LIKED.to_owned()));
                    }
                }
            }
            RETROGRADE => {
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
                let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                let fg = self.c("text");
                let bg = self.c("main");
                glass(&p, r, mix(bg, fg, 0.70), mix(bg, fg, 0.38));
                let at = r.shrink2(vec2(8., 0.));
                clip_text(&p, at, r.center().y, "Library", bold(16.), bg);
                let choices = [
                    ("Liked Songs", Some(LIKED.to_owned())),
                    (
                        "Playing album",
                        (!self.state.ad && self.state.album.uri.starts_with("spotify:album:"))
                            .then(|| self.state.album.uri.clone()),
                    ),
                ];
                for (i, (label, target)) in choices.into_iter().enumerate() {
                    let left = at.left() + 76. + i as f32 * 100.;
                    if left + 94. > at.right() {
                        break;
                    }
                    let button =
                        Rect::from_center_size(pos2(left + 47., r.center().y), vec2(94., 25.));
                    let hit = ui.interact(
                        button,
                        ui.scope_id().with(("retro-home", i)),
                        if target.is_some() {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let top = if hit.hovered() && target.is_some() {
                        fg
                    } else {
                        mix(bg, fg, 0.68)
                    };
                    glass(&p, button, top, mix(bg, fg, 0.35));
                    p.rect_stroke(button, 2, Stroke::new(1., bg), StrokeKind::Inside);
                    p.text(
                        button.center(),
                        Align2::CENTER_CENTER,
                        label,
                        bold(11.),
                        if target.is_some() {
                            bg
                        } else {
                            mix(bg, fg, 0.2)
                        },
                    );
                    if hit.clicked() {
                        if let Some(uri) = target {
                            self.go(Route::Open(uri));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Called *instead of* the stock cover header, not instead of the collection view.
    pub(super) fn extra_collection_header(
        &mut self,
        ui: &mut Ui,
        data: &Collection,
        liked: bool,
    ) -> bool {
        match self.settings.builtin.as_str() {
            RHYTHIA => self.rhythia_wheel(ui, data),
            MIRAGE => {
                self.mirage_stage(ui, Some(data), false);
            }
            RETROGRADE => self.retro_header(ui, data, liked),
            _ => return false,
        };
        true
    }

    fn rhythia_wheel(&mut self, ui: &mut Ui, data: &Collection) {
        let w = ui.available_width().max(1.);
        let (r, _) = ui.allocate_exact_size(vec2(w, 245.), Sense::hover());
        if !ui.is_rect_visible(r) {
            return;
        }
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let bg = self.c("main");
        let tg = self.c("text");
        let sub = self.c("subtext");
        let gold = self.c("accent");
        glass(&p, r, bg, self.c("sidebar"));
        // Contour bands are vector geometry, not an audio analyzer or baked screenshot.
        for band in 0..15 {
            let path = (0..61)
                .map(|i| {
                    let x = i as f32 / 60.;
                    let q = band as f32;
                    pos2(
                        r.left() + x * r.width(),
                        r.top() + q * 21. - 33.
                            + 16. * (x * 8. + q * 0.25).sin()
                            + 10. * (x * 16. - q * 0.13).cos(),
                    )
                })
                .collect();
            p.add(egui::Shape::line(
                path,
                Stroke::new(1., mix(bg, gold, 0.12)),
            ));
        }
        let strip = r.shrink(8.);
        let id = ui.scope_id().with(("rhythia-wheel", &data.ctx));
        let len = data.tracks.len();
        let mut i = ui
            .data_mut(|d| d.get_temp::<usize>(id))
            .unwrap_or_else(|| {
                if self.state.uri.is_empty() {
                    0
                } else {
                    data.tracks
                        .iter()
                        .position(|t| t.uri == self.state.uri)
                        .unwrap_or(0)
                }
            })
            .min(len.saturating_sub(1));
        let narrow = w < 335.;
        let left_w = if narrow { 0. } else { (w * 0.32).min(190.) };
        let wheel = Rect::from_min_max(
            pos2(strip.left() + left_w, strip.top() + 29.),
            pos2(strip.right(), strip.bottom() - 29.),
        );
        let header = Rect::from_min_max(strip.min, pos2(strip.right(), wheel.top()));
        clip_text(
            &p,
            header,
            header.center().y,
            &format!("SONG SELECT   /   {}", data.name),
            bold(14.),
            tg,
        );
        if len == 0 {
            p.text(
                strip.center(),
                Align2::CENTER_CENTER,
                "No tracks in this collection",
                regular(14.),
                sub,
            );
            return;
        }
        if ui.rect_contains_pointer(wheel) {
            let scroll = ui.input_mut(|x| {
                if x.smooth_scroll_delta.y.abs() > 0. {
                    let d = x.smooth_scroll_delta.y;
                    x.smooth_scroll_delta.y = 0.;
                    d
                } else {
                    0.
                }
            });
            // Some high-resolution touchpads emit deltas below 1 pt. Accumulate before stepping.
            let rem = id.with("wheel-delta");
            if scroll != 0. {
                let amount = ui.data_mut(|d| d.get_temp::<f32>(rem)).unwrap_or(0.) + scroll;
                if amount.abs() >= 26. {
                    i = move_cursor(i, len, if amount > 0. { -1 } else { 1 });
                    ui.data_mut(|d| d.insert_temp(rem, 0f32));
                } else {
                    ui.data_mut(|d| d.insert_temp(rem, amount));
                }
            }
        }
        let rows = len.min(3);
        let first = i.saturating_sub(1).min(len - rows);
        let row_h = (wheel.height() / rows as f32).min(62.);
        let mid = i;
        let mut launch = None;
        for (n, t) in data.tracks.iter().enumerate().skip(first).take(rows) {
            let sel = n == mid;
            let xoff = if sel { 0. } else { 11. };
            let y = wheel.top() + (n - first) as f32 * row_h;
            let row = Rect::from_min_max(
                pos2(wheel.left() + xoff, y),
                pos2(wheel.right(), y + row_h - 3.),
            );
            if row.width() < 1. {
                continue;
            }
            let hit = ui.interact(row, id.with(n), Sense::click());
            let tint = if sel {
                self.c("highlight-elevated")
            } else {
                mix(bg, gold, 0.27)
            };
            glass(
                &p,
                row,
                mix(tint, tg, if hit.hovered() { 0.08 } else { 0.01 }),
                tint,
            );
            p.rect_stroke(
                row,
                3,
                Stroke::new(
                    if sel { 2. } else { 1. },
                    mix(tint, gold, if sel { 0.95 } else { 0.5 }),
                ),
                StrokeKind::Inside,
            );
            let art = Rect::from_min_size(
                row.min + vec2(4., 4.),
                Vec2::splat((row.height() - 8.).max(1.)),
            );
            self.cov(&p, art, &t.img, 3., false);
            let line =
                Rect::from_min_max(pos2(art.right() + 7., row.top()), row.max - vec2(6., 0.));
            clip_text(&p, line, row.center().y - 9., &t.name, bold(15.), tg);
            clip_text(
                &p,
                line,
                row.center().y + 10.,
                &format!("{:02}   {}   {}", n + 1, fmt_ms(t.ms), artists(t)),
                regular(11.),
                sub,
            );
            if hit.clicked() {
                i = n;
            }
            if hit.double_clicked() && t.playable && !t.uri.is_empty() && !self.state.ad {
                launch = Some(n);
            }
            hit.on_hover_text("Select track · double-click to play");
        }
        if !narrow {
            let preview = Rect::from_min_max(
                pos2(strip.left(), wheel.top()),
                pos2(wheel.left() - 7., wheel.bottom()),
            );
            let cur = &data.tracks[i];
            let s = (preview.width() - 16.).min(102.).max(1.);
            let art = Rect::from_center_size(
                pos2(preview.center().x, preview.top() + s * 0.5 + 5.),
                Vec2::splat(s),
            );
            p.rect_filled(art.expand(4.), 1, self.c("main-elevated"));
            self.cov(&p, art, &cur.img, 1., false);
            clip_text(&p, preview, art.bottom() + 20., &cur.name, bold(15.), tg);
            clip_text(
                &p,
                preview,
                art.bottom() + 38.,
                &artists(cur),
                regular(12.),
                sub,
            );
        }
        let btn_w = if narrow { 50. } else { 60. };
        let mut x = strip.left();
        for (label, delta) in [("Prev", -1), ("Next", 1), ("Play", 0)] {
            let br = Rect::from_min_size(pos2(x, strip.bottom() - 24.), vec2(btn_w, 24.));
            x += btn_w + 4.;
            let valid = if delta == 0 {
                data.tracks[i].playable && !self.state.ad && !data.tracks[i].uri.is_empty()
            } else {
                move_cursor(i, len, delta) != i
            };
            let hit = ui.interact(
                br,
                id.with(label),
                if valid {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            p.rect_filled(
                br,
                3,
                if valid && hit.hovered() {
                    self.c("highlight")
                } else {
                    self.c("card")
                },
            );
            p.text(
                br.center(),
                Align2::CENTER_CENTER,
                label,
                bold(12.),
                if valid { tg } else { sub },
            );
            if valid && hit.clicked() {
                if delta == 0 {
                    launch = Some(i);
                } else {
                    i = move_cursor(i, len, delta);
                }
            }
        }
        let marker = Rect::from_min_max(pos2(x + 2., strip.bottom() - 24.), strip.max);
        clip_text(
            &p,
            marker,
            strip.bottom() - 12.,
            &format!("{} / {}", i + 1, len),
            mono(11.),
            sub,
        );
        ui.data_mut(|d| d.insert_temp(id, i));
        if let Some(idx) = launch {
            self.play(&data.ctx, Some(&data.tracks[idx]));
        }
    }

    /// The overlay only consumes already-permitted player state, locally decoded covers and
    /// available genuine synced lyrics. Light movement is ambient, never labeled beat analysis.
    fn mirage_stage(&mut self, ui: &mut Ui, page: Option<&Collection>, expanded: bool) {
        let w = ui.available_width().max(1.);
        let h = if expanded {
            (ui.available_height() - 4.).clamp(155., 650.)
        } else {
            242.
        };
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        if !ui.is_rect_visible(r) {
            return;
        }
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let accent = self.glow_color().unwrap_or(self.c("accent"));
        let bg = self.c("main");
        let fg = self.c("text");
        let sub = self.c("subtext");
        let body = r.shrink(8.);
        let floor = mix(bg, accent, 0.28);
        glass(&p, r, mix(bg, accent, 0.12), floor);
        let phase = if self.less_motion || self.state.ad {
            0.
        } else {
            self.progress_ms() as f32 / 6800.
        };
        let c = pos2(body.center().x, body.top() + body.height() * 0.43);
        for n in 0..7 {
            let f = n as f32 / 6.;
            let sx = body.left() + f * body.width();
            let angle = 0.16 * (phase + f * 10.).sin();
            let ex = sx + body.width() * (0.5 - f + angle) * 0.6;
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(sx - 3., r.top()),
                    pos2(sx + 3., r.top()),
                    pos2(ex + body.width() * 0.058, r.bottom()),
                    pos2(ex - body.width() * 0.058, r.bottom()),
                ],
                with_alpha(accent, 0.05),
                Stroke::NONE,
            ));
            p.circle_filled(pos2(sx, body.top()), 2., mix(accent, fg, 0.35));
        }
        for ring in 0..8 {
            let px = (h * 0.20).min(w * 0.39) + ring as f32 * 1.6;
            let path = (0..=96)
                .map(|k| {
                    let a = k as f32 / 96. * std::f32::consts::TAU;
                    let d = px * (1. + 0.08 * (a * 5. + phase + ring as f32 * 0.26).sin());
                    c + vec2(a.cos(), a.sin()) * d
                })
                .collect();
            p.add(egui::Shape::line(
                path,
                Stroke::new(1., mix(floor, accent, 0.33 + 0.07 * ring as f32)),
            ));
        }
        let art = Rect::from_center_size(c, Vec2::splat((h * 0.238).min(w * 0.54)));
        let image = if self.state.ad {
            String::new()
        } else {
            self.state.img.clone()
        };
        self.cov(&p, art, &image, 7., false);
        if let Some(page) = page {
            let head = Rect::from_min_size(body.min, vec2(body.width(), 24.));
            clip_text(&p, head, head.top() + 10., &page.name, bold(15.), fg);
        }
        let lyrics_allowed = crate::lyrics::visible(
            crate::lyrics::extension_on(&self.setup),
            self.info
                .as_ref()
                .is_some_and(|i| crate::lyrics::premium(&i.product)),
        );
        if expanded && !self.state.ad && lyrics_allowed {
            self.ensure_lyrics();
        }
        let line = if self.state.ad || !lyrics_allowed || self.lyrics_for != self.state.uri {
            None
        } else {
            self.lyrics
                .as_ref()
                .and_then(|l| l.as_ref().ok())
                .and_then(|l| {
                    l.line_at(self.progress_ms())
                        .and_then(|idx| l.lines.get(idx))
                })
                .map(|l| l.words.clone())
        };
        let title = if self.state.ad {
            "Advertisement"
        } else if self.state.name.is_empty() {
            "Nothing playing"
        } else {
            self.state.name.as_str()
        };
        let name = if self.state.ad {
            ""
        } else {
            self.state.artists.first().map_or("", |a| a.name.as_str())
        };
        let title = line
            .as_deref()
            .filter(|l| !l.trim().is_empty())
            .unwrap_or(title);
        let y = body.top() + body.height() * 0.77;
        let lane = Rect::from_center_size(pos2(body.center().x, y), vec2(body.width(), 30.));
        let font = bold(if expanded { 25. } else { 19. });
        let text = p.layout_no_wrap(title.to_owned(), font.clone(), fg);
        let tx = (lane.center().x - 0.5 * text.size().x).max(body.left() + 4.);
        clip_text(
            &p,
            Rect::from_min_max(pos2(tx, lane.top()), lane.right_bottom()),
            y,
            title,
            font,
            fg,
        );
        if !name.is_empty() {
            let meta =
                Rect::from_center_size(pos2(body.center().x, y + 22.), vec2(body.width(), 20.));
            p.with_clip_rect(meta.intersect(p.clip_rect())).text(
                meta.center(),
                Align2::CENTER_CENTER,
                name,
                regular(12.),
                sub,
            );
        }
        if !expanded {
            let button = Rect::from_min_size(
                pos2(body.right() - 99., body.bottom() - 23.),
                vec2(99., 23.),
            );
            let hit = ui.interact(button, ui.scope_id().with("mirage-open"), Sense::click());
            p.rect_filled(
                button,
                11,
                mix(bg, accent, if hit.hovered() { 0.35 } else { 0.19 }),
            );
            p.text(
                button.center(),
                Align2::CENTER_CENTER,
                "Enter stage",
                bold(12.),
                fg,
            );
            if hit.clicked() {
                ui.data_mut(|d| d.insert_temp(egui::Id::unique("mirage-immersive"), true));
            }
        }
        if !self.less_motion && self.state.playing && !self.state.ad {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
    }

    pub(super) fn extra_stage_overlay(&mut self, ctx: &egui::Context) {
        let id = egui::Id::unique("mirage-immersive");
        if self.settings.builtin != MIRAGE {
            ctx.data_mut(|d| d.remove_temp::<bool>(id));
            return;
        }
        let mut open = ctx.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        if !ctx.egui_wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::M))
        {
            open = !open;
        }
        if open && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            open = false;
        }
        if open {
            let size = ctx.content_rect().size();
            egui::Window::new("Mirage · immersive stage")
                .id(id.with("stage"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .default_size(vec2(
                    (size.x * 0.9).clamp(160., 1100.),
                    (size.y * 0.75).clamp(190., 650.),
                ))
                .resizable(true)
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| self.mirage_stage(ui, None, true));
        }
        ctx.data_mut(|d| d.insert_temp(id, open));
    }

    /// One-based rank is borrowed from the real queue order. Reorder/remove/play remain
    /// on the host's queue row, rather than a second unconnected list.
    pub(super) fn extra_queue_rank(&self, ui: &mut Ui, n: usize) -> f32 {
        if self.settings.builtin != RHYTHIA {
            return 0.;
        }
        let (r, _) = ui.allocate_exact_size(vec2(29., 27.), Sense::hover());
        let p = ui.painter();
        let tint = self.c("accent");
        p.rect_filled(
            r.shrink(1.),
            3,
            mix(self.c("card"), tint, if n == 0 { 0.25 } else { 0.08 }),
        );
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            format!("{:02}", n + 1),
            mono(11.),
            if n == 0 { tint } else { self.c("subtext") },
        );
        29.
    }

    /// The note lane uses true syllable timestamps (or real line starts), never guesses
    /// beats, lyrics or notes. It supplements the standard seekable lyrics reader below.
    pub(super) fn extra_highway(&self, ui: &mut Ui) {
        if self.settings.builtin != RHYTHIA || self.state.ad || self.lyrics_for != self.state.uri {
            return;
        }
        let Some(Ok(l)) = &self.lyrics else {
            return;
        };
        if !l.timed() {
            return;
        }
        let pos = self.progress_ms();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.), Sense::hover());
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let bg = self.c("main");
        let gold = self.c("accent");
        glass(&p, r, bg, self.c("card"));
        let beat_x = 0.25;
        for i in 0..3 {
            let y = 0.3 + i as f32 * 0.24;
            segment(
                &p,
                r,
                (0., y),
                (1., y),
                Stroke::new(1., mix(bg, gold, 0.22)),
            );
        }
        segment(&p, r, (beat_x, 0.18), (beat_x, 0.9), Stroke::new(2., gold));
        // Ignore elapsed lyrics before the visible six-second window.
        let start = l
            .lines
            .partition_point(|line| (line.ms as f64) < (pos - 1600.))
            .saturating_sub(1);
        for (i, line) in l
            .lines
            .iter()
            .enumerate()
            .skip(start)
            .take_while(|(_, line)| line.ms as f64 <= pos + 5000.)
        {
            let note = |time: u64, n: usize| {
                let x = beat_x + ((time as f64 - pos) / 6400.) as f32;
                if !(0.0..=1.0).contains(&x) {
                    return;
                }
                let at = pos2(
                    r.left() + x * r.width(),
                    r.top() + r.height() * (0.3 + (n % 3) as f32 * 0.24),
                );
                p.circle_filled(at, 4., if x >= beat_x { gold } else { self.c("subtext") });
            };
            if line.word_timed() {
                for (j, s) in line
                    .syllables
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| !s.text.trim().is_empty())
                {
                    note(s.ms, i + j);
                }
            } else {
                note(line.ms, i);
            }
        }
    }

    fn retro_header(&mut self, ui: &mut Ui, data: &Collection, liked: bool) {
        let id = ui.scope_id().with("retro-expanded-cover");
        let expanded = ui.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or(false);
        let (r, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), if expanded { 235. } else { 131. }),
            Sense::hover(),
        );
        if !ui.is_rect_visible(r) {
            return;
        }
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        let text = self.c("text");
        let mid = self.c("main");
        let sub = self.c("subtext");
        glass(&p, r, self.c("sidebar"), mid);
        let cap = Rect::from_min_size(r.min, vec2(r.width(), 22.));
        let silver = mix(mid, text, 0.36);
        glass(&p, cap, mix(mid, text, 0.72), silver);
        segment(&p, cap, (0., 0.), (1., 0.), Stroke::new(1., text));
        clip_text(
            &p,
            cap.shrink2(vec2(7., 0.)),
            cap.center().y,
            "Library  /  Collection",
            bold(11.),
            mid,
        );
        let s: f32 = if expanded { 158. } else { 78. };
        let s = s.min((r.width() * 0.32).max(1.));
        let art = Rect::from_center_size(
            pos2(r.left() + 11. + s / 2., (cap.bottom() + r.bottom()) * 0.5),
            Vec2::splat(s),
        );
        p.rect_filled(art.expand(2.), 1, self.c("shadow"));
        if liked {
            liked_cover(&p, art, self.c("accent"), self.c("button-active"));
        } else {
            self.cov(&p, art, &data.img, 0., false);
        }
        let hit = ui
            .interact(art, id.with("toggle"), Sense::click())
            .on_hover_text(if expanded {
                "Compact artwork"
            } else {
                "Expand artwork"
            });
        if hit.clicked() {
            ui.data_mut(|d| d.insert_temp(id, !expanded));
        }
        let lane = Rect::from_min_max(pos2(art.right() + 13., cap.bottom()), r.max - vec2(7., 0.));
        clip_text(
            &p,
            lane,
            lane.center().y - 20.,
            &data.sub,
            regular(11.),
            sub,
        );
        clip_text(
            &p,
            lane,
            lane.center().y,
            &data.name,
            bold(if expanded { 25. } else { 20. }),
            text,
        );
        clip_text(
            &p,
            lane,
            lane.center().y + 24.,
            &format!(
                "{} tracks   ·   {}",
                data.tracks.len(),
                fmt_total(data.tracks.iter().map(|t| t.ms).sum())
            ),
            regular(12.),
            sub,
        );
        segment(&p, r, (0., 1.), (1., 1.), Stroke::new(2., self.c("shadow")));
    }
    pub(super) fn extra_table_header(
        &self,
        p: &egui::Painter,
        r: Rect,
        dividers: &[f32],
    ) -> Option<Color32> {
        if self.settings.builtin != RETROGRADE {
            return None;
        }
        let bg = self.c("main");
        let fg = self.c("text");
        glass(p, r, mix(bg, fg, 0.75), mix(bg, fg, 0.42));
        segment(p, r, (0., 0.), (1., 0.), Stroke::new(1., fg));
        for x in dividers {
            if *x > 0. && *x < r.width() {
                p.line_segment(
                    [pos2(r.left() + x, r.top()), pos2(r.left() + x, r.bottom())],
                    Stroke::new(1., mix(bg, fg, 0.28)),
                );
            }
        }
        Some(bg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wheel_never_steps_outside_real_collection() {
        for n in [0, 1, 3, 100] {
            for idx in 0..=n {
                for d in [-5, -1, 0, 1, 5] {
                    assert!(move_cursor(idx, n, d) <= n.saturating_sub(1));
                }
            }
        }
        assert_eq!(move_cursor(3, 6, 1), 4);
        assert_eq!(move_cursor(0, 6, -1), 0);
    }

    // Real egui interaction frames and bridge commands, without ever starting Spotify.
    #[test]
    fn native_extra_theme_controls_are_wired() {
        let ctx = egui::Context::default();
        let mut app = std::mem::ManuallyDrop::new(TonApp::test_app(&ctx));
        let (sender, receiver) = std::sync::mpsc::channel();
        app.bridge.tx = sender;
        let page = Collection {
            ctx: "spotify:playlist:test".into(),
            name: "Fictional collection".into(),
            tracks: (0..3)
                .map(|i| Track {
                    uri: format!("spotify:track:fake{i}"),
                    idx: i,
                    name: format!("Fixture {i}"),
                    playable: true,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let mut clock = 0.0;
        let mut run = |app: &mut TonApp, ev: Vec<egui::Event>| {
            clock += 0.1;
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(690., 420.))),
                time: Some(clock),
                events: ev,
                ..Default::default()
            };
            let mut base = egui::Id::NULL;
            let _ = ctx.run_ui(raw, |ui| {
                base = ui.scope_id();
                app.extra_collection_header(ui, &page, false);
                app.extra_stage_overlay(ui.ctx());
            });
            base
        };
        // Position, press and release arrive in separate GUI frames in normal desktop use.
        macro_rules! click {
            ($at:expr) => {{
                let at = $at;
                for _ in 0..3 {
                    run(&mut app, vec![egui::Event::PointerMoved(at)]);
                }
                for pressed in [true, false] {
                    run(
                        &mut app,
                        vec![egui::Event::PointerButton {
                            pos: at,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        }],
                    );
                }
                run(&mut app, vec![]);
                run(&mut app, vec![]);
            }};
        }
        app.settings.builtin = RHYTHIA.into();
        let id = run(&mut app, vec![]).with(("rhythia-wheel", &page.ctx));
        run(&mut app, vec![]);
        let next = ctx.read_response(id.with("Next")).unwrap().rect.center();
        click!(next);
        assert_eq!(ctx.data_mut(|d| d.get_temp::<usize>(id)), Some(1));
        assert!(receiver.try_recv().is_err(), "browsing cannot start a song");
        let play = ctx.read_response(id.with("Play")).unwrap().rect.center();
        click!(play);
        assert!(
            matches!(receiver.try_recv(),Ok(Cmd::Play{ctx,uri,idx:1,..}) if ctx==page.ctx && uri=="spotify:track:fake1")
        );
        app.state.ad = true;
        run(&mut app, vec![]);
        click!(play);
        assert!(receiver.try_recv().is_err());
        app.state.ad = false;
        app.settings.builtin = RETROGRADE.into();
        let id = run(&mut app, vec![]).with("retro-expanded-cover");
        let small = ctx.read_response(id.with("toggle")).unwrap().rect;
        click!(small.center());
        run(&mut app, vec![]);
        assert_eq!(
            ctx.data_mut(|d| d.get_temp::<bool>(id)),
            Some(true),
            "album art control did not toggle"
        );
        let tall = ctx.read_response(id.with("toggle")).unwrap().rect;
        assert!(
            tall.height() > small.height() * 1.5,
            "actual cover rect {small:?} -> {tall:?}"
        );
        app.settings.builtin = MIRAGE.into();
        let id = run(&mut app, vec![]).with("mirage-open");
        let point = ctx.read_response(id).unwrap().rect.center();
        click!(point);
        assert_eq!(
            ctx.data_mut(|d| d.get_temp::<bool>(egui::Id::unique("mirage-immersive"))),
            Some(true)
        );
        run(
            &mut app,
            vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert_eq!(
            ctx.data_mut(|d| d.get_temp::<bool>(egui::Id::unique("mirage-immersive"))),
            Some(false)
        );
        assert!(receiver.try_recv().is_err());
    }
}
