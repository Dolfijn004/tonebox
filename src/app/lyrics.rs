use super::*;

impl TonApp {
    // ---------------------------------------------------------------- main view
    /// Opens the lyrics page and asks Spotify for the lyrics of the song that plays right now.
    pub(super) fn read_lyrics(&mut self) {
        self.ask_lyrics();
        self.go(Route::Lyrics);
    }

    /// Asks Spotify for the lyrics of the song that plays, without changing the page.
    pub(super) fn ask_lyrics(&mut self) {
        self.lyrics = None;
        self.word_asked.clear();
        self.word_times = None;
        self.lyrics_for = self.state.uri.clone();
        self.lyrics_asked_at = Instant::now();
        if self.conn == Conn::Connected {
            self.bridge.send(Cmd::Lyrics);
        } else {
            self.lyrics = Some(Err("Spotify is not running, so there are no lyrics to read.".into()));
        }
    }

    /// Puts the word moments found for this track back on the lines, for when Spotify's answer is
    /// read a second time (a page change asks again, and the fresh answer has no word moments).
    pub(super) fn keep_word_times(&mut self) {
        let Some((id, w)) = self.word_times.as_ref() else { return };
        if self.state.uri.is_empty() || !self.state.uri.ends_with(id.as_str()) {
            return;
        }
        if let Some(Ok(l)) = self.lyrics.as_mut() {
            crate::wordlyrics::apply(l, w);
        }
    }

    /// Asks a free lyrics service for word moments when Spotify only times whole lines. A service
    /// that is down, slow or empty leaves the page exactly as it was: only the line lights up.
    pub(super) fn ask_word_times(&mut self) {
        let Some(Ok(l)) = &self.lyrics else { return };
        // Spotify's own word moments stay the first source; none are asked for when it sends them.
        if !l.timed() || l.lines.iter().any(|line| line.word_timed()) {
            return;
        }
        let id = self.state.uri.rsplit(':').next().unwrap_or("").to_string();
        if id.is_empty() || id == self.word_asked {
            return;
        }
        let req = crate::wordlyrics::Request {
            id: id.clone(),
            title: l.name.clone(),
            artist: l.artist.clone(),
            album: self.state.album.name.clone(),
            // The player reports the length in milliseconds; both services count in seconds.
            secs: (self.state.dur / 1000.0).round().max(0.0) as u64,
        };
        let _ = self.word_out.send((req, l.lines.clone()));
        self.word_asked = id;
    }

    /// Asks again when nothing was asked yet or when the song changed. Nothing is asked while no
    /// song plays, so an empty player does not send a question every frame.
    pub(super) fn ensure_lyrics(&mut self) {
        if self.conn != Conn::Connected || self.state.uri.is_empty() {
            return;
        }
        // "none" means the player had no song yet when the question was asked, so ask again now
        // that one plays. At most once a second, so a slow engine is not flooded.
        let unanswered = matches!(&self.lyrics, Some(Ok(l)) if l.why == "none");
        if (self.state.uri != self.lyrics_for || unanswered) && self.lyrics_asked_at.elapsed() > Duration::from_secs(1) {
            self.ask_lyrics();
        }
    }

    pub(super) fn lyrics_page(&mut self, ui: &mut Ui) {
        self.ensure_lyrics();
        self.ask_word_times();
        let style = self.lyrics_style(ui);
        self.lyrics_backdrop(ui, &style);
        self.extra_highway(ui);
        self.lyrics_view(ui, false, &style);
    }

    /// The colours of the lyrics page, taken from the active theme so it matches the rest of
    /// Tonebox in every dark and light theme.
    pub(super) fn lyrics_style(&self, ui: &Ui) -> crate::lyrics_view::Style {
        crate::lyrics_view::Style::new(self.c("text"), self.c("subtext"), self.c("accent"), self.c("main"), self.c("card"), ui.ctx().pixels_per_point())
    }

    /// The moving backdrop: the blurred cover, the cover's three colours drifting over it and the
    /// theme's own colour, like the full screen. Frozen in place when the system asks for less
    /// motion.
    pub(super) fn lyrics_backdrop(&mut self, ui: &Ui, style: &crate::lyrics_view::Style) {
        let rect = ui.max_rect();
        let url = if self.state.ad || self.state.img.is_empty() { String::new() } else { self.state.img.clone() };
        let (tint, blur) = if url.is_empty() {
            (None, None)
        } else {
            let tint = self.images.tint(&url);
            let blur = self.images.blurred(&url);
            (tint, blur)
        };
        let t = if self.less_motion { 0.0 } else { ui.input(|i| i.time) as f32 };
        crate::lyrics_view::backdrop(ui.painter(), rect, style, tint, blur, t);
    }

    /// The words, with the song and its progress above them, in a reading column that stays
    /// centred and readable from a small window up to a 3440-wide screen. `compact` is the small
    /// window: no kicker, less air, the same look.
    pub(super) fn lyrics_view(&mut self, ui: &mut Ui, compact: bool, style: &crate::lyrics_view::Style) {
        self.ensure_lyrics();
        self.ask_word_times();
        if !self.less_motion {
            ui.ctx().request_repaint_after(Duration::from_millis(crate::lyrics_view::DRIFT_MS));
        }
        let avail_w = ui.available_width();
        let (x0, col_w) = crate::lyrics_view::column(avail_w, compact);
        let (title, who, words_from) = match &self.lyrics {
            Some(Ok(l)) if l.has_lines() => (l.name.clone(), l.artist.clone(), l.words_from.clone()),
            _ => (self.state.name.clone(), self.state.artists.first().map(|a| a.name.clone()).unwrap_or_default(), String::new()),
        };
        let has_lines = matches!(&self.lyrics, Some(Ok(l)) if l.has_lines());
        // The header sits in the same reading column as the lines, so the whole view reads as one
        // column on a wide screen.
        let title_size = if compact { 16.0 } else { 21.0 };
        let top_pad = if compact { 2.0 } else { 12.0 };
        // The top row holds the kicker on the left and the way to the small window on the right.
        let meta_h = if compact { 0.0 } else { 34.0 };
        let title_h = if compact { 21.0 } else { 28.0 };
        let artist_h = if who.trim().is_empty() { 0.0 } else if compact { 17.0 } else { 19.0 };
        let note_h = if words_from.is_empty() || !has_lines { 0.0 } else { 15.0 };
        let bar_h = if compact { 6.0 } else { 8.0 };
        let hdr_h = top_pad + meta_h + title_h + artist_h + note_h + 10.0 + bar_h + if compact { 4.0 } else { 10.0 };
        let (hdr, _) = ui.allocate_exact_size(vec2(avail_w, hdr_h), Sense::hover());
        let p = ui.painter().clone();
        let left = hdr.left() + x0;
        let mut y = hdr.top() + top_pad;
        if !compact {
            p.text(pos2(left, y + meta_h * 0.5), Align2::LEFT_CENTER, "LYRICS", bold(11.0), with_alpha(style.sub, 0.72));
            let label = if self.lyrics_popout { "Window is open" } else { "Open in a window" };
            let g = p.layout_no_wrap(label.to_string(), bold(12.0), style.text);
            let bw = g.size().x + 26.0;
            let br = Rect::from_min_size(pos2(left + col_w - bw, y), vec2(bw, 28.0));
            let resp = ui.interact(br, ui.make_persistent_id("lyrics-popout"), if self.lyrics_popout { Sense::hover() } else { Sense::click() });
            let fill = if resp.hovered() && !self.lyrics_popout { with_alpha(style.text, 0.16) } else { with_alpha(style.text, 0.08) };
            p.rect_filled(br, 14.0, fill);
            p.rect_stroke(br, 14.0, Stroke::new(1.0, with_alpha(style.sub, 0.35)), StrokeKind::Inside);
            let label_col = if self.lyrics_popout { with_alpha(style.text, 0.6) } else if resp.hovered() { style.text } else { mix(style.text, style.sub, 0.2) };
            p.galley(pos2(br.center().x - g.size().x * 0.5, br.center().y - g.size().y * 0.5), g, label_col);
            if resp.clicked() && !self.lyrics_popout {
                self.set_lyrics_window(true);
            }
            y += meta_h;
        }
        if !title.trim().is_empty() {
            text_clip(&p, pos2(left, y), Align2::LEFT_TOP, &title, bold(title_size), style.text, col_w);
        }
        y += title_h;
        if !who.trim().is_empty() {
            text_clip(&p, pos2(left, y), Align2::LEFT_TOP, &who, regular(if compact { 12.5 } else { 13.5 }), with_alpha(style.sub, 0.9), col_w);
            y += artist_h;
        }
        if !words_from.is_empty() && has_lines {
            text_clip(&p, pos2(left, y), Align2::LEFT_TOP, &format!("Word times: {words_from}"), regular(10.5), with_alpha(style.sub, 0.55), col_w);
            y += note_h;
        }
        y += 10.0;
        let bar = Rect::from_min_size(pos2(left, y), vec2(col_w, bar_h));
        let frac = (self.progress_ms() / self.state.dur.max(1.0)).clamp(0.0, 1.0) as f32;
        crate::lyrics_view::progress(&p, bar, frac, style.accent, style.sub);

        let view_h = ui.available_height().max(120.0);
        if !has_lines {
            let msg_size = (col_w / 30.0).clamp(15.0, 22.0);
            ui.horizontal(|ui| {
                ui.add_space(x0 + 2.0);
                ui.vertical(|ui| {
                    ui.set_max_width(col_w);
                    match &self.lyrics {
                        None if self.state.uri.is_empty() => {
                            ui.label(egui::RichText::new(crate::lyrics::empty_message("none")).font(regular(msg_size)).color(with_alpha(style.sub, 0.9)));
                        }
                        None => {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(egui::RichText::new("Looking for the lyrics…").font(regular(msg_size * 0.85)).color(with_alpha(style.sub, 0.9)));
                            });
                        }
                        Some(Err(e)) => {
                            ui.label(egui::RichText::new(e.as_str()).font(regular(msg_size * 0.9)).color(with_alpha(style.sub, 0.9)));
                        }
                        Some(Ok(l)) => {
                            ui.label(egui::RichText::new(crate::lyrics::empty_message(&l.why)).font(regular(msg_size * 0.9)).color(with_alpha(style.sub, 0.9)));
                        }
                    }
                });
            });
            return;
        }
        let pos = self.progress_ms();
        let less_motion = self.less_motion;
        let epoch = self.lyrics_epoch;
        let salt: &'static str = if compact { "lyrics-window" } else { "lyrics" };
        let clicked = if let Some(Ok(l)) = self.lyrics.as_ref() {
            let st = if compact { &mut self.lyrics_pop } else { &mut self.lyrics_main };
            crate::lyrics_view::lines(ui, l, st, style, epoch, col_w, view_h, pos, less_motion, salt)
        } else {
            None
        };
        if let Some(i) = clicked {
            if let Some(ms) = self.lyrics.as_ref().and_then(|r| r.as_ref().ok()).and_then(|l| l.jump_ms(i)) {
                self.jump_to(ms);
            }
        }
    }

    /// Moves playback to a lyric line's own moment. Only a line that has one calls this.
    pub(super) fn jump_to(&mut self, ms: u64) {
        let from = self.progress_ms();
        self.state.pos = ms as f64;
        self.state_at = Instant::now();
        crate::logger::info(&format!("lyrics: jump from {:.0} ms to {ms} ms", from));
        self.control("seek", json!(ms as i64));
        self.notify(format!("Jumped to {}", fmt_ms(ms as f64)));
    }

    /// Opens or closes the lyrics window, and keeps that choice for the next start.
    pub(super) fn set_lyrics_window(&mut self, on: bool) {
        if self.lyrics_popout == on {
            return;
        }
        self.lyrics_popout = on;
        self.settings.lyrics_window = on;
        self.settings.lyrics_window_rect = self.lyrics_win;
        self.save_settings();
        crate::logger::info(if on { "lyrics window: opened" } else { "lyrics window: closed" });
    }

    /// The lyrics in a window of their own, next to the main one, so they can go to a second
    /// screen. It has its own title bar and close button, and it comes back where it stood.
    pub(super) fn lyrics_window(&mut self, ctx: &egui::Context) {
        if !self.lyrics_popout {
            return;
        }
        let id = egui::ViewportId::from_hash_of("tonebox-lyrics-window");
        let [x, y, w, h] = self.lyrics_win;
        let mut builder = egui::ViewportBuilder::default()
            .with_title("Tonebox · Lyrics")
            .with_app_id("tonebox-lyrics")
            .with_inner_size([w.max(340.0), h.max(320.0)])
            .with_min_inner_size([300.0, 260.0])
            .with_resizable(true)
            .with_decorations(true)
            .with_icon(std::sync::Arc::new(logo_icon()));
        // A remembered spot is used only once it means something: (0, 0) is "never moved".
        if x.is_finite() && y.is_finite() && (x.abs() > 1.0 || y.abs() > 1.0) {
            builder = builder.with_position([x, y]);
        }
        let app: &mut TonApp = self;
        ctx.show_viewport_immediate(id, builder, |ctx, _class| {
            let bg = app.c("main");
            egui::CentralPanel::default().frame(Frame::NONE.fill(bg)).show(ctx, |ui| app.lyrics_window_body(ui));
            if ctx.input(|i| i.viewport().close_requested()) {
                app.set_lyrics_window(false);
            }
            // Where it stood, for the next start.
            if let Some(o) = ctx.input(|i| i.viewport().outer_rect) {
                app.lyrics_win[0] = o.left();
                app.lyrics_win[1] = o.top();
            }
            if let Some(r) = ctx.input(|i| i.viewport().inner_rect) {
                app.lyrics_win[2] = r.width();
                app.lyrics_win[3] = r.height();
            }
            // A moved or resized window is written down at most every two seconds, so a drag does
            // not write the file on every frame.
            let moved = app.lyrics_win.iter().zip(app.settings.lyrics_window_rect.iter()).any(|(a, b)| (a - b).abs() > 1.0);
            if moved && app.lyrics_saved_at.elapsed() > Duration::from_secs(2) {
                app.settings.lyrics_window_rect = app.lyrics_win;
                app.save_settings();
                app.lyrics_saved_at = Instant::now();
            }
        });
    }

    /// What the lyrics window shows: the song, a close button and the lines.
    pub(super) fn lyrics_window_body(&mut self, ui: &mut Ui) {
        // The same look as the page in the main window, with less air and its own close button.
        let style = self.lyrics_style(ui);
        self.lyrics_backdrop(ui, &style);
        let (text, sub) = (self.c("text"), self.c("subtext"));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.label(egui::RichText::new("LYRICS").font(bold(11.0)).color(with_alpha(sub, 0.7)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(10.0);
                if icon_button(ui, Icon::Close, 28.0, 0.5, sub, text, true).on_hover_text("Close this window").clicked() {
                    self.set_lyrics_window(false);
                }
            });
        });
        self.lyrics_view(ui, true, &style);
    }

}
