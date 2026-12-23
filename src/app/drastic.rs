//! Native reimplementations. Upstream CSS selectors/scripts intentionally never run.
use super::*;
use crate::themes::drastic::{self, Skin};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub(super) struct Preferences {
    right_jacket: bool,
    still_record: bool,
    shortcuts: Vec<String>,
    hide: Vec<String>,
}
const NAV: [&str; 4] = ["Home", "Search", "Liked", "Stats"];
impl Default for Preferences {
    fn default() -> Self {
        Self {
            right_jacket: false,
            still_record: false,
            shortcuts: NAV.into_iter().map(str::to_owned).collect(),
            hide: vec![],
        }
    }
}
impl Preferences {
    fn ordered(&self) -> Vec<&'static str> {
        let mut out = vec![];
        for item in self.shortcuts.iter().map(String::as_str).chain(NAV) {
            if let Some(name) = NAV.iter().copied().find(|i| *i == item) {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }
    fn move_by(&mut self, label: &str, d: isize) {
        let mut items = self.ordered();
        if let Some(i) = items.iter().position(|k| *k == label) {
            let j = (i as isize + d).clamp(0, items.len() as isize - 1) as usize;
            items.swap(i, j);
            self.shortcuts = items.into_iter().map(str::to_owned).collect();
        }
    }
}
impl TonApp {
    pub(super) fn drastic_skin(&self) -> Option<Skin> {
        // Includes picker names, older bundled presets and externally selected local Spicetify themes.
        if !self.settings.builtin.is_empty() {
            return drastic::skin(&self.settings.builtin);
        }
        if self.settings.follow_spicetify || self.settings.theme.is_empty() {
            drastic::skin(&self.setup.current_theme)
        } else {
            drastic::skin(&self.settings.theme)
        }
    }
    pub(super) fn still_record(&self) -> bool {
        self.settings.drastic.still_record
    }
    pub(super) fn record_motion_option(&mut self, ui: &mut Ui) {
        if self.drastic_skin() == Some(Skin::Turntable)
            && ui
                .checkbox(
                    &mut self.settings.drastic.still_record,
                    "Keep vinyl record still",
                )
                .changed()
        {
            self.save_settings();
        }
    }
    pub(super) fn left_jacket(&self) -> bool {
        self.drastic_skin() == Some(Skin::Dribbblish)
            && !self.settings.drastic.right_jacket
            && self.settings.show_left
            && self.have_state
            && !self.state.ad
    }
    /// Clicking the sleeve retains native artwork navigation/drag; motion can be disabled in Make it yours.
    pub(super) fn vinyl_slot(&mut self, ui: &mut Ui, slot: Rect, url: &str) {
        let (j, d) = drastic::record_rects(slot);
        let phase = if self.still_record() {
            0.0
        } else {
            drastic::record_phase(self.progress_ms())
        };
        drastic::vinyl(ui.painter(), d, phase, self.c("accent"));
        self.cov(&ui.painter().clone(), j, url, 0., false);
        if self.state.playing && !self.still_record() && ui.is_rect_visible(slot) {
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        }
    }
    pub(super) fn dribbblish_header(&mut self, ui: &mut Ui) {
        if self.drastic_skin() != Some(Skin::Dribbblish) {
            return;
        }
        let text = self.c("text");
        let sub = self.c("subtext");
        let a = self.c("accent");
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.add_space(8.);
            for n in self.settings.drastic.ordered() {
                if self.settings.drastic.hide.iter().any(|k| k == n) {
                    continue;
                }
                let (ico, route) = match n {
                    "Home" => (Icon::Home, Route::Home),
                    "Search" => (Icon::Search, Route::Search),
                    "Liked" => (Icon::Heart, Route::Open(LIKED.into())),
                    _ => (Icon::Bars, Route::Stats),
                };
                if icon_button(
                    ui,
                    ico,
                    30.,
                    0.55,
                    if self.route == route { a } else { sub },
                    text,
                    true,
                )
                .on_hover_text(n)
                .clicked()
                {
                    self.go(route);
                }
            }
            ui.menu_button("Sidebar…", |ui| {
                ui.label("Dribbblish sidebar");
                if ui
                    .checkbox(
                        &mut self.settings.drastic.right_jacket,
                        "Right expanded cover",
                    )
                    .on_hover_text("Move the jacket between Your Library and Now Playing.")
                    .changed()
                {
                    changed = true;
                }
                ui.separator();
                let order = self.settings.drastic.ordered();
                for (idx, n) in order.iter().copied().enumerate() {
                    ui.horizontal(|ui| {
                        let mut visible = !self.settings.drastic.hide.iter().any(|k| k == n);
                        if ui.checkbox(&mut visible, n).changed() {
                            self.settings.drastic.hide.retain(|k| k != n);
                            if !visible {
                                self.settings.drastic.hide.push(n.into());
                            }
                            changed = true;
                        }
                        if ui
                            .add_enabled(idx > 0, egui::Button::new("↑"))
                            .on_hover_text("Move earlier")
                            .clicked()
                        {
                            self.settings.drastic.move_by(n, -1);
                            changed = true;
                        }
                        if ui
                            .add_enabled(idx + 1 < order.len(), egui::Button::new("↓"))
                            .on_hover_text("Move later")
                            .clicked()
                        {
                            self.settings.drastic.move_by(n, 1);
                            changed = true;
                        }
                    });
                }
            });
        });
        if changed {
            self.save_settings();
        }
        if self.left_jacket() {
            let size = ui
                .available_width()
                .min(ui.available_height() * 0.32)
                .clamp(50., 204.);
            ui.vertical_centered(|ui| {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
                let url = if self.state.big.is_empty() {
                    self.state.img.clone()
                } else {
                    self.state.big.clone()
                };
                self.cov(&ui.painter().clone(), r, &url, 0., false);
                if resp.on_hover_text(&self.state.name).clicked()
                    && !self.state.album.uri.is_empty()
                {
                    self.go(Route::Open(self.state.album.uri.clone()));
                }
            });
        }
    }
    fn flow_colors(&self) -> [Color32; 2] {
        let scheme = if self.settings.builtin == "Flow Silver" {
            "Silver"
        } else if self.settings.follow_spicetify && self.settings.builtin.is_empty() {
            &self.setup.color_scheme
        } else {
            &self.settings.scheme
        };
        drastic::flow_gradient(scheme)
    }
    pub(super) fn flow_side_gradient(&self, ui: &mut Ui) {
        if self.drastic_skin() == Some(Skin::Flow) {
            drastic::gradient(ui.painter(), ui.max_rect(), self.flow_colors());
        }
    }
    pub(super) fn normalize_flow_palette(&mut self) {
        if self.drastic_skin() != Some(Skin::Flow) {
            return;
        }
        let scheme = if self.settings.builtin == "Flow Silver" {
            "Silver".into()
        } else if self.settings.builtin.is_empty() && self.settings.follow_spicetify {
            self.setup.color_scheme.clone()
        } else {
            self.settings.scheme.clone()
        };
        drastic::readable_flow(&mut self.pal, &scheme);
    }
    /// Real egui buttons retain keyboard focus/Enter/Space semantics and wrap instead of reserving
    /// the width of all three labels. Returns responses so accessibility bounds can be tested.
    pub(super) fn flow_queue_tabs(&mut self, ui: &mut Ui) -> Vec<egui::Response> {
        let tx = self.c("text");
        let text_at_rest = tx;
        let fill = self.c("main-elevated");
        let mut out = vec![];
        Frame::NONE
            .inner_margin(Margin::symmetric(10, 0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6., 4.);
                    for (i, label) in ["Queue", "Recently played", "Now playing view"]
                        .into_iter()
                        .enumerate()
                    {
                        let sel = (i == 0 && !self.recent_tab) || (i == 1 && self.recent_tab);
                        let bg = if sel { tx } else { fill };
                        let fg = if sel { on(tx) } else { text_at_rest };
                        let b = egui::Button::new(
                            egui::RichText::new(label).font(regular(13.)).color(fg),
                        )
                        .fill(bg)
                        .corner_radius(12.)
                        .min_size(vec2(0., 27.));
                        let resp = ui.add(b);
                        if resp.has_focus() {
                            ui.painter().rect_stroke(
                                resp.rect.expand(1.),
                                12.,
                                Stroke::new(2., self.c("accent")),
                                StrokeKind::Inside,
                            );
                        }
                        if resp.clicked() {
                            match i {
                                0 => self.recent_tab = false,
                                1 => {
                                    self.recent_tab = true;
                                    self.recent_for = None;
                                }
                                _ => self.right_mode = RightMode::NowPlaying,
                            }
                        }
                        out.push(resp);
                    }
                });
            });
        out
    }
    pub(super) fn flow_player(&mut self, ui: &mut Ui) {
        let frame = ui.max_rect();
        let bg = self.flow_colors();
        drastic::gradient(ui.painter(), frame, bg);
        let ink = on(bg[0]);
        let soft = mix(ink, bg[0], 0.19);
        let st = self.state.clone();
        let live = self.have_state && self.conn == Conn::Connected;
        let inset = 14.;
        let inner = frame.shrink2(vec2(inset, 9.));
        ui.scope_builder(UiBuilder::new().max_rect(inner),|ui|{
          egui::ScrollArea::vertical().id_salt("flow-rail-scroll").auto_shrink([false,false]).show(ui,|ui|{
            ui.vertical_centered(|ui|{
                let w=ui.available_width();ui.add_space(8.);
                ui.label(egui::RichText::new("NOW PLAYING").font(bold(12.)).color(soft));ui.add_space(9.);
                let (r,resp)=ui.allocate_exact_size(Vec2::splat(w.clamp(64.,154.)),Sense::click());
                if st.ad || !self.have_state {ui.painter().rect_filled(r,5.,bg[1]);ui.painter().text(r.center(),Align2::CENTER_CENTER,if st.ad{"AD"}else{"♪"},bold(22.),ink);} else {
                    let url=if st.big.is_empty(){&st.img}else{&st.big};self.cov(&ui.painter().clone(),r,url,0.,false);
                    if resp.on_hover_text(&st.name).clicked() && !st.album.uri.is_empty(){self.go(Route::Open(st.album.uri.clone()));}
                }
                let title=if st.ad{"Advertisement"}else if !self.have_state{"Nothing playing"}else{&st.name};
                ui.add(egui::Label::new(egui::RichText::new(title).font(bold(16.)).color(ink)).truncate()).on_hover_text(title);
                let artists=if st.ad {"Spotify ad · plays in full".into()}else{artists_line(&st)};
                ui.add(egui::Label::new(egui::RichText::new(&artists).color(soft)).truncate()).on_hover_text(artists);
                ui.add_space(10.);
                let p=self.progress_ms(); let frac=if st.dur>0.{(p/st.dur).clamp(0.,1.) as f32}else{0.};
                let shown=self.seek_drag.unwrap_or(frac);
                let sw=(w-8.).clamp(60.,150.);self.bar_width=sw;
                let (resp,f)=slider_bar(ui,sw,shown,mix(ink,bg[0],0.64),ink,ink,ink,live && st.can_seek && !st.ad && st.dur>0.);
                if let Some(f)=f{self.seek_drag=Some(f);}
                if (resp.drag_stopped()||resp.clicked()) && let Some(f)=self.seek_drag.take(){
                    let ms=f as f64*st.dur;self.state.pos=ms;self.state_at=Instant::now();self.control("seek",json!(ms as i64));
                }
                ui.label(egui::RichText::new(format!("{} / {}",fmt_ms(shown as f64*st.dur),fmt_ms(st.dur))).font(mono(12.)).color(ink));
                ui.add_space(4.);
                for (ico,label,cmd,allowed,active) in [
                    (Icon::Shuffle,"Shuffle","shuffle",!st.ad,st.shuffle),
                    (Icon::Prev,"Previous","prev",st.can_prev && !st.ad,false),
                    (if st.playing{Icon::Pause}else{Icon::Play},if st.playing{"Pause"}else{"Play"},"toggle",true,false),
                    (Icon::Next,"Next","next",st.can_next && !st.ad,false),
                    (if st.repeat==2{Icon::RepeatOne}else{Icon::Repeat},"Repeat","repeat",!st.ad,st.repeat>0),
                ]{
                    // Match stock restrictions exactly, including ad, disconnected and disabled states.
                    let b=icon_button(ui,ico,if cmd=="toggle"{42.}else{30.},0.58,ink,ink,live&&allowed);
                    if active{ui.painter().circle_filled(b.rect.right_center()-vec2(2.,0.),2.,ink);}
                    if b.on_hover_text(label).clicked(){self.control(cmd,json!(null));}
                }
                ui.add_space(6.);
                let mut open=ui.ctx().data(|d|d.get_temp::<bool>(egui::Id::unique("flow-more")).unwrap_or(false));
                if ui.toggle_value(&mut open,"Full controls").on_hover_text("Show the standard player controls too, including volume, devices, queue and lyrics.").changed(){
                    ui.ctx().data_mut(|d|d.insert_temp(egui::Id::unique("flow-more"),open));
                }
            });
          });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn labels(s: &egui::Shape, o: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => o.push(t.galley.text().into()),
            egui::Shape::Vec(g) => {
                for s in g {
                    labels(s, o)
                }
            }
            _ => {}
        }
    }
    #[test]
    fn corrupt_or_older_local_shortcut_order_is_healed_and_does_not_duplicate() {
        let mut p: Preferences =
            serde_json::from_str(r#"{"shortcuts":["Stats","Home","Home","bad"],"hide":["Liked"]}"#)
                .unwrap();
        assert_eq!(p.ordered(), ["Stats", "Home", "Search", "Liked"]);
        p.move_by("Stats", -1);
        assert_eq!(p.ordered()[0], "Stats");
        p.move_by("Liked", -1);
        assert_eq!(p.ordered(), ["Stats", "Home", "Liked", "Search"]);
        let restored: Preferences =
            serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(restored.ordered(), p.ordered());
        assert_eq!(restored.hide, ["Liked"]);
        assert!(!restored.still_record);
    }
    #[test]
    fn production_vertical_rail_renders_real_service_state_offline_without_sending_commands() {
        let ctx = egui::Context::default();
        let mut app = std::mem::ManuallyDrop::new(TonApp::test_app(&ctx));
        app.settings.builtin = "Marketplace: Flow".into();
        app.settings.scheme = "Ocean".into();
        app.have_state = true;
        app.state.name = "Orbital Postcard".into();
        app.state.dur = 195000.;
        app.state.pos = 65000.;
        assert_eq!(app.drastic_skin(), Some(Skin::Flow));
        assert_eq!(app.flow_colors(), drastic::flow_gradient("Ocean"));
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1366., 800.))),
            ..Default::default()
        };
        let mut used = Rect::NOTHING;
        let out = ctx.run_ui(raw, |ui| {
            let w = drastic::flow_width(ui.max_rect().size()).unwrap();
            egui::Panel::right("flow-test")
                .exact_size(w)
                .frame(Frame::NONE)
                .show(ui, |ui| {
                    used = ui.max_rect();
                    app.flow_player(ui);
                });
        });
        let mut txt = vec![];
        for clipped in &out.shapes {
            labels(&clipped.shape, &mut txt);
        }
        for expected in [
            "NOW PLAYING",
            "Orbital Postcard",
            "1:05 / 3:15",
            "Full controls",
        ] {
            assert!(
                txt.iter().any(|s| s == expected),
                "{expected} not in {txt:?}"
            );
        }
        assert!(used.left() > 1100. && used.width() <= 221. && used.height() > 700.);
    }
    #[test]
    fn dribbblish_dock_is_reversible_and_never_takes_over_an_ad() {
        let ctx = egui::Context::default();
        let mut app = std::mem::ManuallyDrop::new(TonApp::test_app(&ctx));
        app.settings.builtin = "Marketplace: Dribbblish".into();
        app.have_state = true;
        app.settings.show_left = true;
        assert!(app.left_jacket());
        app.settings.drastic.right_jacket = true;
        assert!(!app.left_jacket());
        app.settings.drastic.right_jacket = false;
        app.state.ad = true;
        assert!(!app.left_jacket());
        app.state.ad = false;
        app.settings.show_left = false;
        assert!(!app.left_jacket());
        app.settings.builtin = "Marketplace: Turntable".into();
        app.settings.scheme = "turntable".into();
        assert_eq!(app.drastic_skin(), Some(Skin::Turntable));
        assert!(!app.still_record());
    }
}

#[cfg(test)]
mod queue_layout_tests {
    use super::*;
    #[test]
    fn every_flow_queue_tab_fits_clicks_and_has_keyboard_activation_at_three_viewport_widths() {
        for width in [960., 1366., 1920.] {
            let ctx = egui::Context::default();
            let mut app = std::mem::ManuallyDrop::new(TonApp::test_app(&ctx));
            app.settings.builtin = "Marketplace: Flow".into();
            app.settings.scheme = "Ocean".into();
            app.normalize_flow_palette();
            app.right_mode = RightMode::Queue;
            let rail = crate::themes::drastic::flow_width(vec2(width, 800.)).unwrap_or(0.);
            let remaining = width - rail;
            let w = panel_sizes(remaining, true, 320.)
                .1
                .unwrap_or((remaining * 0.32).clamp(245., 305.));
            // Exercise the same native button row and real panel constraints as the app, no mocked click dispatch.
            let paint = |events: Vec<egui::Event>, app: &mut TonApp| {
                let mut hit = vec![];
                let mut region = Rect::NOTHING;
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 800.))),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run_ui(raw, |ui| {
                    if rail > 0. {
                        egui::Panel::right("qa-flow")
                            .exact_size(rail)
                            .frame(Frame::NONE)
                            .show(ui, |_| {});
                    }
                    egui::Panel::right("qa-npv")
                        .exact_size(w)
                        .frame(Frame::NONE)
                        .show(ui, |ui| {
                            region = ui.max_rect();
                            hit = app
                                .flow_queue_tabs(ui)
                                .into_iter()
                                .map(|r| (r.id, r.rect))
                                .collect();
                        });
                });
                (region, hit)
            };
            let _ = paint(vec![], &mut app);
            let (region, hit) = paint(vec![], &mut app);
            assert_eq!(hit.len(), 3);
            for (i, (_, r)) in hit.iter().enumerate() {
                assert!(
                    region.expand(0.1).contains_rect(*r),
                    "{width}: tab {i} {r:?} outside {region:?}"
                );
                for (_, other) in hit.iter().skip(i + 1) {
                    assert!(!r.intersects(*other), "{width}: touching tabs");
                }
            }
            // Give the second button focus; a real keyboard activation must switch to History.
            ctx.memory_mut(|m| m.request_focus(hit[1].0));
            let key = |pressed| egui::Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            let _ = paint(vec![key(true)], &mut app);
            let _ = paint(vec![key(false)], &mut app);
            assert!(
                app.recent_tab,
                "{width}: Enter did not select Recently played"
            );
            ctx.memory_mut(|m| m.request_focus(hit[2].0));
            let _ = paint(vec![key(true)], &mut app);
            let _ = paint(vec![key(false)], &mut app);
            assert!(
                app.right_mode == RightMode::NowPlaying,
                "{width}: Now playing unavailable"
            );
        }
    }
}
