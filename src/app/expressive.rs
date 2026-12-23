//! Native egui rendering; upstream styles/scripts are reference data, never loaded as scripts.
use super::*;
use crate::themes::expressive::{Kind, kind};

impl TonApp {
    pub(super) fn expressive_kind(&self) -> Option<Kind> {
        kind(&self.settings.builtin)
    }
    pub(super) fn expressive_frame(&self, ui: &mut Ui, role: &str) {
        let Some(k) = self.expressive_kind() else {
            return;
        };
        if k == Kind::Ziro {
            return;
        }
        let r = ui.max_rect().shrink(1.0);
        if r.width() < 40. || r.height() < 24. {
            return;
        }
        let p = ui.painter();
        let hot = ui.ctx().pointer_hover_pos().is_some_and(|x| r.contains(x));
        let color = self.c(if hot { "accent" } else { "border-inactive" });
        p.rect_stroke(
            r,
            if k == Kind::Text { 0. } else { 2. },
            Stroke::new(1., color),
            StrokeKind::Inside,
        );
        let title = if k == Kind::Text {
            role.to_string()
        } else {
            format!("~/{}", role.to_ascii_lowercase())
        };
        let font = mono(11.);
        let galley = p.layout_no_wrap(title, font, self.c(if hot { "accent" } else { "subtext" }));
        let pos = r.left_top() + vec2(12., 0.);
        let g = Rect::from_min_size(pos, galley.size());
        p.rect_filled(g.expand2(vec2(4., 0.)), 0., self.c("main"));
        p.galley(pos, galley, self.c("subtext"));
        if k == Kind::Terminal && role == "Nav" && r.width() >= 920. {
            // Clear of the logo and back/forward buttons at the left of the one-row top bar.
            let b = Rect::from_center_size(pos2(r.left() + 171., r.center().y), vec2(88., 28.));
            if ui
                .put(
                    b,
                    egui::Button::new(
                        egui::RichText::new("> shell")
                            .font(mono(13.))
                            .color(self.c("accent")),
                    )
                    .corner_radius(2.),
                )
                .on_hover_text("Open command palette (Ctrl/Cmd+Shift+K)")
                .clicked()
            {
                let id = egui::Id::unique("tonebox-native-terminal-shell-v1");
                ui.ctx().data_mut(|d| {
                    let mut s = d.get_temp::<TerminalState>(id).unwrap_or_default();
                    s.open = true;
                    s.focus = true;
                    s.boot_until = -1.;
                    d.insert_temp(id, s);
                });
            }
        }
    }

    pub(super) fn expressive_banner(&self, ui: &mut Ui) {
        let Some(k @ (Kind::Text | Kind::Terminal)) = self.expressive_kind() else {
            return;
        };
        let width = ui.available_width();
        if width < 220. {
            return;
        }
        let (r, _) = ui.allocate_exact_size(
            vec2(width, if k == Kind::Text { 78. } else { 45. }),
            Sense::hover(),
        );
        let p = ui.painter();
        if k == Kind::Text {
            let block = "#####  ###  #   # ##### ####   ###  #   #\n  #   #   # ##  # #     #   # #   #  # # \n  #   #   # # # # ####  ####  #   #   #  \n  #   #   # #  ## #     #   # #   #  # # \n  #    ###  #   # ##### ####   ###  #   #";
            p.text(
                r.left_center() + vec2(16., 0.),
                Align2::LEFT_CENTER,
                block,
                mono(if width < 350. { 8. } else { 10. }),
                self.c("accent"),
            );
        } else {
            p.text(
                r.left_top() + vec2(16., 5.),
                Align2::LEFT_TOP,
                "tonebox@terminal:~$ ls library",
                mono(15.),
                self.c("accent"),
            );
            p.text(
                r.left_top() + vec2(16., 24.),
                Align2::LEFT_TOP,
                "Ctrl/Cmd + Shift + K  /  command palette",
                mono(11.),
                self.c("subtext"),
            );
        }
    }

    pub(super) fn expressive_cover(&mut self, p: &egui::Painter, r: Rect, url: &str) -> bool {
        if self.expressive_kind() != Some(Kind::Terminal)
            || url.is_empty()
            || r.width() < 16.
            || r.height() < 12.
            || !p.clip_rect().intersects(r)
        {
            return false;
        }
        if url.contains('|') {
            let tiles: Vec<_> = url.split('|').filter(|u| !u.is_empty()).take(4).collect();
            if tiles.len() < 4 {
                return tiles
                    .first()
                    .is_some_and(|u| self.expressive_cover(p, r, u));
            }
            let size = r.size() / 2.;
            let mut any = false;
            for (i, u) in tiles.into_iter().enumerate() {
                let cell = Rect::from_min_size(
                    r.min + vec2((i % 2) as f32 * size.x, (i / 2) as f32 * size.y),
                    size,
                );
                if self.expressive_cover(p, cell, u) {
                    any = true
                } else {
                    p.rect_filled(cell, 0., self.c("sidebar"));
                }
            }
            return any;
        }
        let Some(samples) = self.images.ascii_samples(url) else {
            return false;
        };
        let cols = (r.width() / 6.).clamp(4., 32.) as usize;
        let rows = (r.height() / 10.).clamp(2., 16.) as usize;
        let art = ascii_string(&samples, cols, rows);
        let font = (r.width() / (cols as f32 * 0.64))
            .min(r.height() / (rows as f32 * 1.25))
            .clamp(3., 16.);
        p.rect_filled(r, 1., self.c("sidebar"));
        p.with_clip_rect(r.intersect(p.clip_rect())).text(
            r.center(),
            Align2::CENTER_CENTER,
            art,
            mono(font),
            self.c("accent"),
        );
        true
    }

    pub(super) fn expressive_overlay(&mut self, ctx: &egui::Context) {
        let id = egui::Id::unique("tonebox-native-terminal-shell-v1");
        if self.expressive_kind() != Some(Kind::Terminal) {
            ctx.data_mut(|d| d.remove::<TerminalState>(id));
            return;
        }
        let mut s = ctx
            .data_mut(|d| d.get_temp::<TerminalState>(id))
            .unwrap_or_default();
        let now = ctx.input(|i| i.time);
        let motion = ctx.global_style().animation_time > 0.;
        if s.last_action < 0. {
            s.last_action = now;
            if motion {
                s.boot_until = now + 0.9;
            }
        }
        let active = ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key { .. }
                        | egui::Event::Text(_)
                        | egui::Event::PointerButton { .. }
                        | egui::Event::PointerMoved(_)
                        | egui::Event::MouseWheel { .. }
                )
            })
        });
        if active {
            s.last_action = now;
            s.boot_until = -1.;
            s.rain = false;
        }
        if self.state.playing {
            s.last_action = now;
            s.rain = false
        }
        let toggle = ctx.input_mut(|i| {
            let m = i.modifiers;
            m.shift && !m.alt && m.command && i.consume_key(m, egui::Key::K)
        });
        if toggle {
            s.open = !s.open;
            s.focus = s.open;
            s.rain = false;
        }
        if s.open {
            s.last_action = now;
        }
        if motion && s.idle_enabled && !s.open && !self.state.playing && now - s.last_action >= 120.
        {
            s.rain = true;
        }
        if motion && s.idle_enabled && !s.open && !self.state.playing && !s.rain {
            ctx.request_repaint_after(Duration::from_secs_f64(
                (120. - (now - s.last_action)).clamp(1., 120.),
            ));
        }
        if s.crt {
            let bounds = ctx.content_rect();
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, id.with("crt")));
            let count = (bounds.height() / 4.).clamp(0., 900.) as usize;
            for y in 0..count {
                let y = bounds.top() + y as f32 * 4.;
                p.line_segment(
                    [pos2(bounds.left(), y), pos2(bounds.right(), y)],
                    Stroke::new(0.7, Color32::from_black_alpha(24)),
                );
            }
        }
        if motion && s.boot_until > now && !s.open {
            let bounds = ctx.content_rect();
            let r = Rect::from_center_size(
                bounds.center(),
                vec2((bounds.width() - 36.).clamp(170., 350.), 98.),
            );
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, id.with("boot")));
            p.rect_filled(r, 2., self.c("sidebar"));
            p.rect_stroke(r, 2., Stroke::new(1., self.c("accent")), StrokeKind::Inside);
            p.text(
                r.min + vec2(14., 9.),
                Align2::LEFT_TOP,
                "tonebox :: terminal",
                mono(15.),
                self.c("accent"),
            );
            let lines = if s.boot_until - now > 0.6 {
                "[ok] native renderer"
            } else if s.boot_until - now > 0.3 {
                "[ok] native renderer\n[ok] cover glyphs"
            } else {
                "[ok] native renderer\n[ok] cover glyphs\n[ok] command palette"
            };
            p.text(
                r.min + vec2(14., 34.),
                Align2::LEFT_TOP,
                lines,
                mono(12.),
                self.c("subtext"),
            );
            ctx.request_repaint_after(Duration::from_millis(95));
        }
        if s.rain && motion {
            let r = ctx.content_rect().shrink2(vec2(6., 30.));
            if r.is_positive() {
                let p =
                    ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, id.with("rain")));
                p.rect_filled(r, 1., self.c("sidebar"));
                let cols = (r.width() / 18.).clamp(1., 100.) as usize;
                let rows = (r.height() / 17.).max(1.) as usize;
                for x in 0..cols {
                    let head = ((now * (3. + (x % 5) as f64)) as usize + x * 19) % (rows + 8);
                    for i in 0..8 {
                        let y = (head + rows + 8 - i) % (rows + 8);
                        if y >= rows {
                            continue;
                        }
                        let ch = b"01:;+-*/"[((head + x * 3 + i * 7) % 8) as usize] as char;
                        p.text(
                            r.min + vec2(x as f32 * 18., y as f32 * 17.),
                            Align2::LEFT_TOP,
                            ch,
                            mono(13.),
                            mix(self.c("accent-active"), self.c("sidebar"), i as f32 / 8.),
                        );
                    }
                }
                ctx.request_repaint_after(Duration::from_millis(115));
            }
        }
        if s.open {
            let modal = egui::Modal::new(id.with("modal"))
                .frame(
                    Frame::new()
                        .fill(self.c("main"))
                        .stroke(Stroke::new(1., self.c("accent")))
                        .inner_margin(Margin::same(18)),
                )
                .show(ctx, |ui| {
                    ui.set_width((ctx.content_rect().width() - 64.).clamp(180., 510.));
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("~ / command palette")
                                .font(mono(17.))
                                .color(self.c("accent")),
                        );
                        if ui.small_button("Close").clicked() {
                            s.open = false
                        }
                    });
                    ui.separator();
                    ui.label(
                        egui::RichText::new(&s.reply)
                            .font(mono(13.))
                            .color(self.c("text")),
                    );
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("$")
                                .font(mono(15.))
                                .color(self.c("accent")),
                        );
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut s.line)
                                .desired_width(ui.available_width() - 50.)
                                .font(mono(14.))
                                .hint_text("help"),
                        );
                        if s.focus {
                            r.request_focus();
                            s.focus = false
                        }
                        let submit =
                            r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if submit || ui.button("Run").clicked() {
                            let line = std::mem::take(&mut s.line);
                            s.reply = self.expressive_command(line.trim(), &mut s);
                            s.focus = true;
                        }
                    });
                });
            if modal.should_close() {
                s.open = false
            }
        }
        ctx.data_mut(|d| d.insert_temp(id, s));
    }
    fn expressive_command(&mut self, line: &str, s: &mut TerminalState) -> String {
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
        let arg = arg.trim();
        match (cmd,arg){
            ("help","")|("","")=>"help · stats · play · pause · next · back · shuffle · repeat\ngoto home|search|library · search <query>\nmatrix · idle on|off · crt on|off · boot · clear".into(),
            ("clear","")=>String::new(),
            ("stats","")=>if !self.have_state{"No track loaded.".into()}else{format!("{} / {}\n{}   {} / {}",self.state.name,artists_line(&self.state),self.state.album.name,fmt_ms(self.progress_ms()),fmt_ms(self.state.dur))},
            ("goto","home")=>{self.go(Route::Home);s.open=false;"Home".into()},
            ("goto","library")=>{self.settings.show_left=true;s.open=false;"Library".into()},
            ("goto","search")|("search",_) if cmd=="goto" || !arg.is_empty()=>{self.go(Route::Search);self.search_q=(if cmd=="goto"{""}else{arg}).chars().take(240).collect();self.search_edit=Instant::now();self.focus_search=true;s.open=false;"Search".into()},
            ("boot","")=>{s.open=false;s.boot_until=s.last_action+0.9;"Boot preview".into()},
            ("crt","on"|"off")=>{s.crt=arg=="on";format!("CRT scanlines {arg} for this session.")},
            ("matrix","")=>{s.open=false;s.rain=true;"Rain on. Move the pointer or press a key to leave.".into()},
            ("idle","on"|"off")=>{s.idle_enabled=arg=="on";format!("Idle rain {arg} for this session.")},
            ("play"|"pause"|"next"|"back"|"shuffle"|"repeat","")=>{
                if self.conn!=Conn::Connected || !self.have_state{return "Player is offline.".into()}
                if self.state.ad || (cmd=="next"&&!self.state.can_next) || (cmd=="back"&&!self.state.can_prev){return "Unavailable for this item.".into()}
                match cmd{"play" if !self.state.playing =>self.control("toggle",json!(null)),"pause" if self.state.playing=>self.control("toggle",json!(null)),"next"=>self.control("next",json!(null)),"back"=>self.control("prev",json!(null)),"shuffle"=>self.control("shuffle",json!(null)),"repeat"=>self.control("repeat",json!(null)),_=>{}}
                format!("> {cmd}")
            }
            _=>"Unknown command. Type help.".into(),
        }
    }
}
#[cfg(test)]
pub(super) fn shell_open(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        d.get_temp::<TerminalState>(egui::Id::unique("tonebox-native-terminal-shell-v1"))
    })
    .is_some_and(|s| s.open)
}

#[derive(Clone)]
struct TerminalState {
    open: bool,
    focus: bool,
    line: String,
    reply: String,
    rain: bool,
    idle_enabled: bool,
    last_action: f64,
    boot_until: f64,
    crt: bool,
}
impl Default for TerminalState {
    fn default() -> Self {
        Self {
            open: false,
            focus: false,
            line: String::new(),
            reply: "Type help for available commands.".into(),
            rain: false,
            idle_enabled: true,
            last_action: -1.,
            boot_until: -1.,
            crt: false,
        }
    }
}

/// Exact galley heights, rather than a fixed image box, drive a text-only collection header.
pub(super) struct TextHeader {
    pub title: std::sync::Arc<egui::Galley>,
    pub type_y: f32,
    pub title_y: f32,
    pub meta_y: f32,
    pub height: f32,
}
pub(super) fn text_header(
    p: &egui::Painter,
    title: &str,
    width: f32,
    color: Color32,
) -> TextHeader {
    let w = width.max(1.0);
    let type_y = 16.0;
    let label_h = p
        .layout_no_wrap("Ag".to_owned(), regular(14.), color)
        .size()
        .y;
    let size = if w < 280. {
        26.
    } else if w < 440. {
        32.
    } else {
        38.
    };
    let mut job = egui::text::LayoutJob::single_section(
        title.into(),
        egui::TextFormat {
            font_id: bold(size),
            color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: w,
        max_rows: 2,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    let title = p.layout_job(job);
    let title_y = type_y + label_h + 8.;
    let meta_y = title_y + title.size().y + 10.;
    let height = meta_y + label_h + 18.;
    TextHeader {
        title,
        type_y,
        title_y,
        meta_y,
        height,
    }
}
pub(super) fn seek_rect(k: Option<Kind>, original: Rect, player: Rect) -> Rect {
    if k == Some(Kind::Ziro) && player.width() > 120. {
        Rect::from_min_size(
            player.left_top() + vec2(10., 0.),
            vec2(player.width() - 20., 16.),
        )
    } else {
        original
    }
}
pub(super) fn seek_widget(
    ui: &mut Ui,
    width: f32,
    frac: f32,
    track: Color32,
    fill: Color32,
    accent: Color32,
    knob: Color32,
    enabled: bool,
    k: Option<Kind>,
) -> (egui::Response, Option<f32>) {
    let Some(k) = k else {
        return slider_bar(ui, width, frac, track, fill, accent, knob, enabled);
    };
    let (r, resp) = ui.allocate_exact_size(
        vec2(width.max(1.), 16.),
        if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    let out = if enabled && (resp.dragged() || resp.clicked() || resp.is_pointer_button_down_on()) {
        resp.interact_pointer_pos()
            .map(|pos| ((pos.x - r.left()) / r.width()).clamp(0., 1.))
    } else {
        None
    };
    let f = out.unwrap_or(frac).clamp(0., 1.);
    let p = ui.painter();
    let a = if enabled { accent } else { track };
    match k {
        Kind::Ziro => {
            let h = if resp.hovered() { 6. } else { 3. };
            let bar = Rect::from_center_size(r.center(), vec2(r.width(), h));
            p.rect_filled(bar, 0., track);
            let end = bar.left() + bar.width() * f;
            p.rect_filled(Rect::from_min_max(bar.min, pos2(end, bar.bottom())), 0., a);
            p.circle_filled(pos2(end, bar.center().y), 6., knob);
            p.circle_stroke(pos2(end, bar.center().y), 6., Stroke::new(2., a));
        }
        Kind::Text | Kind::Terminal => {
            let step = if k == Kind::Text { 7. } else { 5. };
            let n = (r.width() / step).ceil().max(1.) as usize;
            for x in 0..n {
                let x0 = r.left() + step * x as f32;
                let x1 = (x0 + step - 2.).min(r.right());
                if x1 > x0 {
                    p.line_segment(
                        [pos2(x0, r.center().y), pos2(x1, r.center().y)],
                        Stroke::new(
                            3.,
                            if x0 - r.left() < f * r.width() {
                                a
                            } else {
                                track
                            },
                        ),
                    );
                }
            }
        }
    }
    (resp, out)
}

fn ascii_string(samples: &[u8; 512], cols: usize, rows: usize) -> String {
    let cols = cols.clamp(1, 32);
    let rows = rows.clamp(1, 16);
    let mut out = String::with_capacity((cols + 1) * rows);
    let ramp = b" .:-=+*#%@";
    for y in 0..rows {
        if y > 0 {
            out.push('\n')
        }
        for x in 0..cols {
            let value = samples[(y * 16 / rows) * 32 + x * 32 / cols];
            out.push(ramp[(value as usize * (ramp.len() - 1) + 127) / 255] as char)
        }
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compact_header_separates_title_and_metadata_at_any_width() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let families = fonts.families[&egui::FontFamily::Proportional].clone();
        fonts
            .families
            .insert(egui::FontFamily::Name("bold".into()), families);
        ctx.set_fonts(fonts);
        let _ = ctx.run_ui(Default::default(), |ui| {
            for w in [110., 180., 270., 380., 560., 920.] {
                for title in [
                    "Liked Songs",
                    "A fictional two-line collection with a deliberately long title",
                ] {
                    let h = text_header(ui.painter(), title, w, Color32::WHITE);
                    assert!(h.title.rows.len() <= 2);
                    assert!(h.meta_y >= h.title_y + h.title.size().y + 8.);
                    assert!(h.height >= h.meta_y + 20.);
                    assert!(h.title_y >= h.type_y + 16.);
                }
            }
        });
    }
    #[test]
    fn actual_shortcut_opens_the_terminal_and_switching_profiles_clears_it() {
        let c = egui::Context::default();
        let mut app = std::mem::ManuallyDrop::new(TonApp::test_app(&c));
        app.settings.builtin = "Terminal".into();
        let mut raw = egui::RawInput::default();
        let m = egui::Modifiers {
            command: true,
            ctrl: true,
            shift: true,
            ..Default::default()
        };
        raw.events.push(egui::Event::ModifiersChanged(m));
        raw.events.push(egui::Event::Key {
            key: egui::Key::K,
            physical_key: Some(egui::Key::K),
            pressed: true,
            repeat: false,
            modifiers: m,
        });
        let _ = c.run_ui(raw, |_| app.expressive_overlay(&c));
        assert!(shell_open(&c));
        app.settings.builtin = "Ziro".into();
        let _ = c.run_ui(Default::default(), |_| app.expressive_overlay(&c));
        assert!(!shell_open(&c));
    }
    #[test]
    fn shell_is_local_and_offline_safe() {
        let ctx = egui::Context::default();
        let mut app = std::mem::ManuallyDrop::new(TonApp::test_app(&ctx));
        let mut st = TerminalState::default();
        app.conn = Conn::Searching;
        app.have_state = false;
        assert_eq!(
            app.expressive_command("play", &mut st),
            "Player is offline."
        );
        assert_eq!(
            app.expressive_command("rm /", &mut st),
            "Unknown command. Type help."
        );
        assert!(app.expressive_command("help", &mut st).contains("goto"));
        assert_eq!(app.expressive_command("stats", &mut st), "No track loaded.");
        app.expressive_command("idle off", &mut st);
        assert!(!st.idle_enabled);
        app.expressive_command("matrix", &mut st);
        assert!(st.rain);
        app.expressive_command("goto search", &mut st);
        assert!(app.search_q.is_empty());
        app.expressive_command("search searchlights", &mut st);
        assert_eq!(app.search_q, "searchlights");
    }
    #[test]
    fn real_luminance_controls_the_glyphs() {
        let mut px = [0; 512];
        for y in 0..16 {
            for x in 16..32 {
                px[y * 32 + x] = 255
            }
        }
        assert_eq!(ascii_string(&px, 4, 2), "  @@\n  @@");
    }
    #[test]
    fn only_ziro_moves_the_actual_scrubber() {
        let p = Rect::from_min_size(pos2(0., 500.), vec2(900., 80.));
        let c = Rect::from_min_size(pos2(250., 550.), vec2(400., 16.));
        assert_eq!(seek_rect(Some(Kind::Ziro), c, p).width(), 880.);
        assert_eq!(seek_rect(Some(Kind::Text), c, p), c);
    }
}
