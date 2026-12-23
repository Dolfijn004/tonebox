//! Original native port of the mcloud floating music console. No CSS/JS execution, OS impersonation
//! or secondary artwork provider. See themes/mcloud/README.md for the pinned reference and scope.
use super::*;

pub(super) fn family(s: &str) -> bool {
    let n = s.trim().strip_prefix("Marketplace: ").unwrap_or(s.trim());
    n.eq_ignore_ascii_case("mcloud") || n.eq_ignore_ascii_case("AppleMusicMac")
}
/// Keep the floating console on the window axis, like Home + Search. The full-width
/// bottom strip is reserved before either sidebar, so no library or queue inset belongs here.
pub(super) fn capsule(frame: Rect) -> Option<Rect> {
    let width = (frame.width() - 64.).min(700.);
    (width >= 460. && frame.height() >= 70.).then(|| {
        Rect::from_center_size(
            pos2(frame.center().x, frame.bottom() - 16. - 27.),
            vec2(width, 54.),
        )
    })
}
fn offset(overflow: f32, seconds: f64) -> f32 {
    if overflow <= 0. || !seconds.is_finite() {
        return 0.;
    }
    let travel = overflow as f64 / 29.;
    let hold = 1.6;
    let phase = seconds.rem_euclid(travel * 2. + hold * 2.);
    if phase < hold {
        0.
    } else if phase < hold + travel {
        ((phase - hold) * 29.) as f32
    } else if phase < hold * 2. + travel {
        overflow
    } else {
        ((hold * 2. + travel * 2. - phase) * 29.) as f32
    }
}
fn rolling(p: &egui::Painter, r: Rect, old: &str, new: &str, frac: f32, col: Color32, right: bool) {
    let f = mono(11.);
    let glyph = 7.1;
    let chars: Vec<_> = new.chars().collect();
    let mut prev: Vec<_> = old.chars().rev().collect();
    prev.resize(chars.len(), ' ');
    prev.reverse();
    let x = if right {
        r.right() - glyph * chars.len() as f32
    } else {
        r.left()
    };
    let painter = p.with_clip_rect(r.intersect(p.clip_rect()));
    for (i, ch) in chars.into_iter().enumerate() {
        let at = pos2(x + glyph * i as f32, r.center().y);
        if frac < 1. && prev[i] != ch {
            painter.text(
                at - vec2(0., r.height() * frac),
                Align2::LEFT_CENTER,
                prev[i],
                f.clone(),
                col,
            );
            painter.text(
                at + vec2(0., r.height() * (1. - frac)),
                Align2::LEFT_CENTER,
                ch,
                f.clone(),
                col,
            );
        } else {
            painter.text(at, Align2::LEFT_CENTER, ch, f.clone(), col);
        }
    }
}
impl TonApp {
    pub(super) fn mcloud_on(&self) -> bool {
        if !self.settings.builtin.is_empty() {
            family(&self.settings.builtin)
        } else if self.settings.follow_spicetify || self.settings.theme.is_empty() {
            family(&self.setup.current_theme)
        } else {
            family(&self.settings.theme)
        }
    }
    pub(super) fn mcloud_sidebar(&mut self, ui: &mut Ui) {
        if !self.mcloud_on() {
            return;
        }
        let sub = self.c("subtext");
        let text = self.c("text");
        let red = self.c("button");
        let top = ui.max_rect();
        let top_ink = mix(self.c("sidebar"), self.c("main"), 0.08);
        ui.painter().rect_filled(top, 8., top_ink);
        ui.add_space(9.);
        ui.horizontal(|ui| {
            ui.add_space(10.);
            ui.label(egui::RichText::new("Music").font(bold(20.)).color(text));
        });
        ui.horizontal(|ui| {
            ui.add_space(10.);
            for (name, ico, route) in [
                ("Home", Icon::Home, Route::Home),
                ("Search", Icon::Search, Route::Search),
                ("Favorites", Icon::Heart, Route::Open(LIKED.into())),
            ] {
                if icon_button(
                    ui,
                    ico,
                    31.,
                    0.56,
                    if self.route == route { red } else { sub },
                    text,
                    true,
                )
                .on_hover_text(name)
                .clicked()
                {
                    self.go(route);
                }
            }
        });
        let mut picks: Vec<(String, String)> = vec![];
        for c in self
            .library
            .iter()
            .filter(|c| c.pinned || self.settings.lib_pinned.contains(&c.uri))
            .take(3)
        {
            picks.push((c.name.clone(), c.uri.clone()));
        }
        let mut history: Vec<(String, String)> = vec![];
        for route in self.back.iter().rev() {
            if let Route::Open(uri) = route
                && !history.iter().any(|(_, u)| u == uri)
                && let Some(c) = self.library.iter().find(|c| &c.uri == uri)
            {
                history.push((c.name.clone(), uri.clone()));
                if history.len() == 3 {
                    break;
                }
            }
        }
        for (group, items, ico) in [
            ("Pinned", picks, Icon::Pin),
            ("Recently viewed", history, Icon::Clock),
        ] {
            if items.is_empty() {
                continue;
            }
            ui.horizontal(|ui| {
                ui.add_space(12.);
                ui.label(egui::RichText::new(group).font(bold(12.)).color(sub));
            });
            for (name, uri) in items {
                let (r, b) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 25.), Sense::click());
                if b.hovered() {
                    ui.painter()
                        .rect_filled(r.shrink2(vec2(5., 1.)), 6., self.c("highlight"));
                }
                let position = r.left_center() + vec2(19., 0.);
                icons::paint(
                    ui.painter(),
                    Rect::from_center_size(position, Vec2::splat(13.)),
                    ico,
                    red,
                );
                text_clip(
                    ui.painter(),
                    position + vec2(18., 0.),
                    Align2::LEFT_CENTER,
                    &name,
                    regular(13.),
                    text,
                    r.width() - 60.,
                );
                if b.on_hover_text(&name).clicked() {
                    self.go(Route::Open(uri));
                }
            }
        }
        ui.separator();
    }
    /// Wide color-matched hero from the artist page, with the original art fitted, never cropped or blurred.
    pub(super) fn mcloud_artist_header(&mut self, ui: &mut Ui, data: &Collection, base: Color32) {
        let w = ui.available_width();
        let h = (w * 0.49 + 48.).clamp(264., 380.);
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let p = ui.painter().clone();
        let main = self.c("main");
        let top = mix(base, main, 0.55);
        let bottom = mix(base, main, 0.85);
        crate::themes::drastic::gradient(&p, r, [top, bottom]);
        let side = (h - 108.).min(w - 48.).max(40.);
        let art = Rect::from_center_size(
            pos2(r.center().x, r.top() + 16. + side / 2.),
            Vec2::splat(side),
        );
        self.cov(&p, art, &data.img, 0., false);
        let fg = on(bottom);
        text_clip(
            &p,
            pos2(r.center().x, art.bottom() + 10.),
            Align2::CENTER_TOP,
            &data.sub,
            regular(13.),
            fg,
            w - 32.,
        );
        text_clip(
            &p,
            pos2(r.center().x, art.bottom() + 30.),
            Align2::CENTER_TOP,
            &data.name,
            bold(if w > 520. { 40. } else { 30. }),
            fg,
            w - 32.,
        );
    }
    pub(super) fn mcloud_player(&mut self, ui: &mut Ui) {
        let Some(r) = capsule(ui.max_rect()) else {
            self.player_bar(ui);
            return;
        };
        let st = self.state.clone();
        let txt = self.c("text");
        let sub = self.c("subtext");
        let red = self.c("button");
        let enabled = self.conn == Conn::Connected && self.have_state;
        let p = ui.painter().clone();
        let fill = mix(self.c("sidebar"), self.c("text"), 0.13);
        p.rect_filled(
            r.translate(vec2(0., 4.)).expand(1.),
            27.,
            with_alpha(Color32::BLACK, 0.22),
        );
        p.rect_filled(r, 27., fill);
        // A curved edge reflection, not an OS blur of windows beneath ToneBox.
        p.line_segment(
            [
                pos2(r.left() + 31., r.top() + 1.),
                pos2(r.right() - 31., r.top() + 1.),
            ],
            Stroke::new(1.0, with_alpha(txt, 0.28)),
        );
        p.rect_stroke(
            r,
            27.,
            Stroke::new(1., with_alpha(txt, 0.24)),
            StrokeKind::Inside,
        );
        let mut cursor = r.left() + 12.;
        let mut button =
            |ui: &mut Ui, ico: Icon, label: &str, allow: bool, active: bool, width: f32| {
                let dest = Rect::from_center_size(
                    pos2(cursor + width * 0.5, r.center().y),
                    vec2(width, width),
                );
                cursor += width;
                let response = ui
                    .scope_builder(UiBuilder::new().max_rect(dest), |ui| {
                        icon_button(
                            ui,
                            ico,
                            width,
                            0.58,
                            if active { red } else { txt },
                            txt,
                            allow,
                        )
                    })
                    .inner;
                response.on_hover_text(label).clicked()
            };
        if button(
            ui,
            Icon::Shuffle,
            "Shuffle",
            enabled && !st.ad,
            st.shuffle,
            24.,
        ) {
            self.control("shuffle", json!(null));
        }
        if button(
            ui,
            Icon::Prev,
            "Previous",
            enabled && !st.ad && st.can_prev,
            false,
            27.,
        ) {
            self.control("prev", json!(null));
        }
        if button(
            ui,
            if st.playing { Icon::Pause } else { Icon::Play },
            if st.playing { "Pause" } else { "Play" },
            enabled,
            false,
            32.,
        ) {
            self.control("toggle", json!(null));
        }
        if button(
            ui,
            Icon::Next,
            "Next",
            enabled && !st.ad && st.can_next,
            false,
            27.,
        ) {
            self.control("next", json!(null));
        }
        if button(
            ui,
            if st.repeat == 2 {
                Icon::RepeatOne
            } else {
                Icon::Repeat
            },
            "Repeat",
            enabled && !st.ad,
            st.repeat > 0,
            24.,
        ) {
            self.control("repeat", json!(null));
        }
        let art = Rect::from_center_size(pos2(cursor + 22., r.center().y - 3.), Vec2::splat(32.));
        if self.have_state && !st.ad {
            self.cov(&p, art, &st.img, 3., false);
        } else {
            p.rect_filled(art, 3., self.c("card"));
        }
        if ui
            .interact(art, ui.scope_id().with("mcloud-cover"), Sense::click())
            .on_hover_text("Now Playing")
            .clicked()
        {
            self.settings.show_npv = true;
            self.right_mode = RightMode::NowPlaying;
            self.save_settings();
        }
        let right = r.right() - 76.;
        let left = art.right() + 8.;
        let tx = Rect::from_min_max(pos2(left, r.top() + 4.), pos2(right, r.top() + 22.));
        let subt = Rect::from_min_max(pos2(left, r.top() + 22.), pos2(right, r.top() + 38.));
        let scr = Rect::from_min_max(
            pos2(art.left(), r.bottom() - 17.),
            pos2(right, r.bottom() - 1.),
        );
        let hover = ui.rect_contains_pointer(scr) || self.seek_drag.is_some();
        let pct = if st.dur > 0. {
            (self.progress_ms() / st.dur).clamp(0., 1.) as f32
        } else {
            0.
        };
        let pos = self.seek_drag.unwrap_or(pct) as f64 * st.dur;
        let mute_motion = self.settings.mcloud_still;
        let title = if st.ad {
            "Advertisement"
        } else if !self.have_state {
            "Nothing playing"
        } else {
            &st.name
        };
        if hover && self.have_state {
            let frac = if mute_motion || !st.playing || self.seek_drag.is_some() {
                1.
            } else {
                (pos.rem_euclid(1000.) / 170.).min(1.) as f32
            };
            let trect = Rect::from_center_size(
                pos2((left + right) * 0.5, r.center().y - 7.),
                vec2(right - left, 17.),
            );
            rolling(
                &p,
                trect,
                &fmt_ms((pos - 1000.).max(0.)),
                &fmt_ms(pos),
                frac,
                txt,
                false,
            );
            rolling(
                &p,
                trect,
                &format!("-{}", fmt_ms((st.dur - pos + 1000.).max(0.))),
                &format!("-{}", fmt_ms((st.dur - pos).max(0.))),
                frac,
                sub,
                true,
            );
            if frac < 1. {
                ui.ctx().request_repaint_after(Duration::from_millis(32));
            }
        } else {
            let t = ui.ctx().input(|i| i.time);
            let g = p.layout_no_wrap(title.to_owned(), bold(13.), txt);
            let overflow = (g.size().x - tx.width()).max(0.);
            let running = !mute_motion && st.playing && !st.buffering && overflow > 0.;
            let dx = if running { offset(overflow, t) } else { 0. };
            p.with_clip_rect(tx.intersect(ui.clip_rect())).galley(
                pos2(tx.left() - dx, tx.center().y - g.size().y * 0.5),
                g,
                txt,
            );
            if running {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
            text_clip(
                &p,
                subt.left_center(),
                Align2::LEFT_CENTER,
                &artists_line(&st),
                regular(12.),
                sub,
                subt.width(),
            );
            if ui
                .interact(tx, ui.scope_id().with("mcloud-title"), Sense::click())
                .on_hover_text(title)
                .clicked()
                && !st.ad
                && !st.album.uri.is_empty()
            {
                self.go(Route::Open(st.album.uri.clone()));
            }
        }
        let fraction = self.seek_drag.unwrap_or(pct).clamp(0., 1.);
        let track =
            Rect::from_center_size(scr.center(), vec2(scr.width(), if hover { 7. } else { 3. }));
        p.rect_filled(track, 4., mix(fill, txt, 0.22));
        if fraction > 0. {
            p.rect_filled(
                Rect::from_min_max(
                    track.min,
                    pos2(track.left() + track.width() * fraction, track.bottom()),
                ),
                4.,
                txt,
            );
        }
        self.bar_width = scr.width();
        let ok = enabled && !st.ad && st.can_seek && st.dur > 0.;
        let seek = ui
            .interact(
                scr,
                ui.scope_id().with("mcloud-seek"),
                if ok {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                },
            )
            .on_hover_text("Seek in this track");
        if ok
            && (seek.dragged() || seek.clicked() || seek.drag_stopped())
            && let Some(pt) = seek.interact_pointer_pos()
        {
            let f = ((pt.x - scr.left()) / scr.width()).clamp(0., 1.);
            if seek.clicked() || seek.drag_stopped() {
                self.seek_drag = None;
                self.state.pos = f as f64 * st.dur;
                self.state_at = Instant::now();
                self.control("seek", json!(self.state.pos as i64));
            } else {
                self.seek_drag = Some(f);
            }
        }
        let qr = Rect::from_center_size(pos2(r.right() - 54., r.center().y), Vec2::splat(29.));
        if ui
            .scope_builder(UiBuilder::new().max_rect(qr), |ui| {
                icon_button(ui, Icon::Queue, 29., 0.56, sub, txt, true)
            })
            .inner
            .on_hover_text("Playing Next")
            .clicked()
        {
            self.right_mode = RightMode::Queue;
            self.settings.show_npv = true;
            self.save_settings();
        }
        let mr = Rect::from_center_size(pos2(r.right() - 24., r.center().y), Vec2::splat(29.));
        ui.scope_builder(UiBuilder::new().max_rect(mr), |ui| {
            ui.menu_button("⋯", |ui| {
                ui.set_min_width(155.);
                if ui
                    .checkbox(&mut self.settings.mcloud_still, "Reduce player motion")
                    .changed()
                {
                    self.save_settings();
                }
                if crate::lyrics::visible(
                    crate::lyrics::extension_on(&self.setup),
                    self.info
                        .as_ref()
                        .is_some_and(|i| crate::lyrics::premium(&i.product)),
                ) && ui.button("Lyrics").clicked()
                {
                    self.read_lyrics();
                    ui.close();
                }
                if ui.button("Full player controls").clicked() {
                    self.settings.mcloud_full_controls = true;
                    self.save_settings();
                    ui.close();
                }
            });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capsule_centers_on_window_at_supported_widths_and_stays_inside_the_strip() {
        for w in [524., 650., 800., 960., 1440., 1920., 2560.] {
            let frame = Rect::from_min_size(pos2(7.5, 600.), vec2(w, 76.));
            let r = capsule(frame).unwrap();
            assert!(frame.contains_rect(r));
            assert_eq!(r.size(), vec2((w - 64.).min(700.), 54.));
            assert_eq!(r.center().x, frame.center().x);
            assert_eq!(frame.bottom() - r.bottom(), 16.);
        }
        for size in [vec2(523., 76.), vec2(900., 69.)] {
            assert!(capsule(Rect::from_min_size(egui::Pos2::ZERO, size)).is_none());
        }
        assert_eq!(offset(120., 0.), 0.);
        assert_eq!(offset(120., 1.), 0.);
        for t in [1.8, 2.4, 6., 7., 100000.] {
            assert!((0.0..=120.).contains(&offset(120., t)));
        }
        assert!(family("Marketplace: mcloud") && family("AppleMusicMac"));
        assert!(!family("mcloud-extra"));
    }
    #[test]
    fn actual_console_draws_music_metadata_and_does_not_change_connection_or_progress() {
        let ctx = egui::Context::default();
        let mut app = std::mem::ManuallyDrop::new(TonApp::test_app(&ctx));
        app.settings.builtin = "Marketplace: mcloud".into();
        app.have_state = true;
        app.state.name = "Orbital Postcard".into();
        app.state.pos = 21000.;
        app.state.dur = 195000.;
        app.settings.mcloud_still = true;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1440., 900.))),
            ..Default::default()
        };
        let output = ctx.run_ui(raw, |ui| {
            egui::Panel::bottom("mc-testbar")
                .exact_size(76.)
                .frame(Frame::NONE)
                .show(ui, |ui| app.mcloud_player(ui));
        });
        assert!(app.mcloud_on());
        assert_eq!(app.state.pos, 21000.);
        assert!(!app.state.playing);
        assert!(output.shapes.iter().any(
            |s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="Orbital Postcard")
        ));
    }
}
