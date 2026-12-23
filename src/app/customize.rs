use super::*;

impl TonApp {
    /// Reads custom.js (at start-up, or when another editor saved it) and runs it if it's on.
    pub(super) fn load_custom_js(&mut self, first: bool) {
        self.js_stamp = custom::stamp(&custom::js_path());
        let text = std::fs::read_to_string(custom::js_path()).ok();
        let editing = self.js_text != self.js_saved;
        match text {
            Some(t) => {
                if !editing {
                    self.js_text = t.clone();
                }
                let changed = t != self.js_saved;
                self.js_saved = t;
                if self.settings.custom_js && (first || changed) {
                    self.start_script();
                }
            }
            None if first => {
                self.js_text = custom::JS_EXAMPLE.to_string();
                self.js_saved = self.js_text.clone();
            }
            None => {
                // The file is gone. A script that ran has to stop, or its menu and buttons stay in
                // the window with nothing behind them.
                if !self.js_saved.trim().is_empty() {
                    self.js_saved.clear();
                    self.js_text.clear();
                    // Stop the script in the page whatever the switch says: a script that ran must
                    // not keep its menu and buttons when its file is gone.
                    self.stop_script();
                    crate::logger::info("custom.js is gone: the script was stopped");
                }
            }
        }
        if first {
            custom::write_agents_guide();
        }
        if first && !custom::css_path().exists() {
            self.css_text = custom::CSS_EXAMPLE.to_string();
            self.css_saved = self.css_text.clone();
        }
    }

    pub(super) fn start_script(&mut self) {
        let code = self.js_saved.trim().to_string();
        self.script_status = None;
        self.bridge.send(Cmd::UserScript(if code.is_empty() { None } else { Some(self.js_saved.clone()) }));
    }

    pub(super) fn stop_script(&mut self) {
        self.bridge.send(Cmd::UserScript(None));
        self.script_status = None;
    }

    pub(super) fn save_css(&mut self) {
        let _ = std::fs::create_dir_all(custom::dir());
        match std::fs::write(custom::css_path(), &self.css_text) {
            Ok(()) => {
                self.css_saved = self.css_text.clone();
                self.theme_stamp = None;
                self.restyle = true;
                self.notify("CSS saved and applied");
            }
            Err(e) => self.notify(format!("Couldn't save custom.css: {e}")),
        }
    }

    pub(super) fn save_js(&mut self) {
        let _ = std::fs::create_dir_all(custom::dir());
        match std::fs::write(custom::js_path(), &self.js_text) {
            Ok(()) => {
                self.js_saved = self.js_text.clone();
                self.js_stamp = custom::stamp(&custom::js_path());
                if self.settings.custom_js {
                    self.script_log.push(("info".into(), "Saved; running it again".into()));
                    self.start_script();
                    self.notify("Script saved and running");
                } else {
                    self.notify("Script saved (switch it on to run it)");
                }
            }
            Err(e) => self.notify(format!("Couldn't save custom.js: {e}")),
        }
    }

    /// What the person's script asked of Tonebox.
    pub(super) fn take_script_ui(&mut self, v: serde_json::Value) {
        let pairs = |x: &serde_json::Value| -> Vec<(String, String)> {
            x.as_array().map(|a| a.iter().map(|i| (i["id"].as_str().unwrap_or("").to_string(), i["label"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default()
        };
        let (menu, buttons) = custom::script_ui(self.settings.custom_js, pairs(&v["menu"]), pairs(&v["buttons"]));
        self.script_menu = menu;
        self.script_buttons = buttons;
        let mut colors = BTreeMap::new();
        if let Some(m) = v["colors"].as_object() {
            for (k, c) in m {
                match c.as_str().and_then(custom::parse_color) {
                    Some(c) => {
                        colors.insert(k.clone(), c);
                    }
                    None => self.script_log.push(("warn".into(), format!("setColor({k}): not a colour Tonebox can read"))),
                }
            }
        }
        if colors != self.script_colors {
            self.script_colors = colors;
            self.restyle = true;
        }
        for n in v["notes"].as_array().into_iter().flatten() {
            if let Some(n) = n.as_str() {
                self.notify(n.to_string());
            }
        }
        for o in v["out"].as_array().into_iter().flatten() {
            self.script_log.push((o["kind"].as_str().unwrap_or("log").to_string(), o["text"].as_str().unwrap_or("").to_string()));
        }
        let over = self.script_log.len().saturating_sub(300);
        self.script_log.drain(..over);
    }

    /// The script's own song-menu items, under the song menu.
    pub(super) fn script_menu_items(&mut self, ui: &mut Ui, uri: &str) {
        if self.script_menu.is_empty() {
            return;
        }
        ui.separator();
        for (id, label) in self.script_menu.clone() {
            if ui.button(label).clicked() {
                self.bridge.send(Cmd::UserAction(id, uri.to_string()));
                ui.close();
            }
        }
    }

    /// The person's own CSS and JavaScript: editors, what was applied, the script's output, and a
    /// reference of what Tonebox understands.
    pub(super) fn customize_page(&mut self, ui: &mut Ui) {
        let text = self.c("text");
        let sub = self.c("subtext");
        let card = with_alpha(self.c("main-elevated"), 0.9);
        let accent = self.c("accent");
        let err = self.c("notification-error");
        self.header_gradient(ui, accent, 220.0);
        egui::ScrollArea::vertical().id_salt("customize").auto_shrink([false, false]).show(ui, |ui| {
            let pad = content_pad(ui.available_width());
            let w = ui.available_width() - pad * 2.0;
            ui.add_space(28.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Customize").font(bold(48.0)).color(text));
                    ui.label(egui::RichText::new("Your own CSS for Tonebox's look, and your own JavaScript for new menu items, buttons and behaviour. Both are kept as files in Tonebox's settings folder, so any editor works too.").font(regular(14.0)).color(sub));
                    ui.label(egui::RichText::new("Want an AI to make one? Point your AI agent at this folder (Open folder, or Copy folder path): its AGENTS.md explains everything Tonebox supports, with working examples.").font(regular(14.0)).color(sub));
                });
            });
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.spacing_mut().item_spacing.x = 8.0;
                let el = self.c("main-elevated");
                for (i, label) in ["CSS", "JavaScript", "Reference"].iter().enumerate() {
                    if chip(ui, label, self.custom_tab == i as u8, el, text, text).clicked() {
                        self.custom_tab = i as u8;
                    }
                }
                ui.add_space(12.0);
                if ui.add(egui::Button::new(egui::RichText::new("Open folder").font(regular(13.0)).color(text)).frame(false)).clicked() {
                    let _ = std::fs::create_dir_all(custom::dir());
                    let _ = std::process::Command::new(if cfg!(target_os = "windows") { "explorer" } else { "xdg-open" }).arg(custom::dir()).spawn();
                }
                if ui.add(egui::Button::new(egui::RichText::new("Copy folder path").font(regular(13.0)).color(text)).frame(false)).clicked() {
                    custom::write_agents_guide();
                    ui.ctx().copy_text(custom::dir().display().to_string());
                    self.notify("Folder path copied");
                }
            });
            ui.add_space(14.0);
            let editor_font = mono(13.0);
            match self.custom_tab {
                0 => {
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        let mut use_css = self.settings.custom_css;
                        if ui.checkbox(&mut use_css, egui::RichText::new("Use my CSS").font(regular(14.0)).color(text)).changed() {
                            self.settings.custom_css = use_css;
                            self.save_settings();
                            self.restyle = true;
                        }
                        let dirty = self.css_text != self.css_saved || !custom::css_path().exists();
                        if ui.add_enabled(dirty, egui::Button::new(egui::RichText::new("Save and apply  (Ctrl+S)").font(bold(13.0)).color(on(accent))).fill(accent).corner_radius(14)).clicked() {
                            self.save_css();
                        }
                        if ui.add_enabled(self.css_text != self.css_saved, egui::Button::new("Undo changes").frame(false)).clicked() {
                            self.css_text = self.css_saved.clone();
                        }
                        if ui.add(egui::Button::new("Insert example").frame(false)).clicked() {
                            self.css_text = custom::CSS_EXAMPLE.to_string();
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        let r = ui.add(egui::TextEdit::multiline(&mut self.css_text).code_editor().font(editor_font.clone()).desired_rows(22).desired_width(w).background_color(card));
                        if r.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
                            self.save_css();
                        }
                    });
                    ui.add_space(10.0);
                    let info = self.css_info.clone();
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        ui.vertical(|ui| {
                            let applied = if !self.settings.custom_css { "Your CSS is switched off.".to_string() } else if info.applied.is_empty() { "Nothing applied yet.".to_string() } else { format!("Applied: {}.", info.applied.join(", ")) };
                            ui.label(egui::RichText::new(applied).font(regular(13.0)).color(text));
                            for u in info.unsupported.iter().take(30) {
                                ui.label(egui::RichText::new(format!("Not used: {u}")).font(regular(12.0)).color(sub));
                            }
                        });
                    });
                }
                1 => {
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        ui.label(egui::RichText::new("Your script runs inside Spotify's engine with access to your Spotify account, just like a Spicetify extension. Only run code you understand or trust.").font(regular(13.0)).color(sub));
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        let mut run_js = self.settings.custom_js;
                        if ui.checkbox(&mut run_js, egui::RichText::new("Run my script").font(regular(14.0)).color(text)).changed() {
                            self.settings.custom_js = run_js;
                            self.save_settings();
                            if run_js { self.start_script() } else { self.stop_script() }
                        }
                        let dirty = self.js_text != self.js_saved || !custom::js_path().exists();
                        if ui.add_enabled(dirty, egui::Button::new(egui::RichText::new("Save and run  (Ctrl+S)").font(bold(13.0)).color(on(accent))).fill(accent).corner_radius(14)).clicked() {
                            self.save_js();
                        }
                        if ui.add_enabled(self.settings.custom_js, egui::Button::new("Run again").frame(false)).clicked() {
                            self.start_script();
                        }
                        if ui.add_enabled(self.js_text != self.js_saved, egui::Button::new("Undo changes").frame(false)).clicked() {
                            self.js_text = self.js_saved.clone();
                        }
                        if ui.add(egui::Button::new("Insert example").frame(false)).clicked() {
                            self.js_text = custom::JS_EXAMPLE.to_string();
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        let r = ui.add(egui::TextEdit::multiline(&mut self.js_text).code_editor().font(editor_font.clone()).desired_rows(20).desired_width(w).background_color(card));
                        if r.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
                            self.save_js();
                        }
                    });
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        let status = match (&self.script_status, self.settings.custom_js) {
                            (_, false) => "Not running.".to_string(),
                            (None, true) => if self.conn == Conn::Connected { "Starting...".into() } else { "Runs once Spotify's engine is connected.".into() },
                            (Some(Ok(())), true) => format!("Running: {} menu item(s), {} button(s).", self.script_menu.len(), self.script_buttons.len()),
                            (Some(Err(e)), true) => format!("Stopped with an error: {e}"),
                        };
                        ui.label(egui::RichText::new(status).font(bold(13.0)).color(text));
                        if ui.add_enabled(!self.script_log.is_empty(), egui::Button::new("Clear output").frame(false)).clicked() {
                            self.script_log.clear();
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        Frame::new().fill(card).corner_radius(6).inner_margin(Margin::same(10)).show(ui, |ui| {
                            ui.set_width(w - 20.0);
                            ui.set_min_height(80.0);
                            if self.script_log.is_empty() {
                                ui.label(egui::RichText::new("Output from Tonebox.log() and console.log() shows up here.").font(editor_font.clone()).color(sub));
                            }
                            for (kind, line) in self.script_log.iter().rev().take(80).collect::<Vec<_>>().into_iter().rev() {
                                let col = match kind.as_str() { "error" => err, "warn" => mix(text, err, 0.4), "info" => sub, _ => text };
                                ui.label(egui::RichText::new(line).font(editor_font.clone()).color(col));
                            }
                        });
                    });
                }
                _ => {
                    let rows: Vec<(String, String)> = vec![
                        (":root { --spice-<name>: <colour>; }".into(), "Any of the colours below. Colours: #rgb, #rrggbb, #rrggbbaa, rgb(), rgba() or a common name.".into()),
                        ("--spice-rgb-<name>: r, g, b".into(), "The same, written the way Spicetify's colors.css does.".into()),
                        ("--tonebox-zoom: 1.2  (or zoom: 120%)".into(), "Makes everything bigger or smaller.".into()),
                        ("body { font-family: \"Name\", ... }".into(), "The first installed font in the list becomes Tonebox's font.".into()),
                        ("--tonebox-mono-font: \"Name\"".into(), "The font for times and code.".into()),
                        ("body { background; color }".into(), "Main background and text colour.".into()),
                        (".Root__main-view, .Root__nav-bar, .Root__right-sidebar { background-color }".into(), "The three panels; they share one colour (--spice-main).".into()),
                        (".Root__top-container, .Root__now-playing-bar { background-color }".into(), "The window behind the panels, the top bar and the player bar; one colour (--spice-sidebar).".into()),
                        (".main-card-card { background-color }".into(), "Cards and empty covers (--spice-card).".into()),
                        ("Tonebox.addSongMenuItem(label, uri => ...)".into(), "Adds an item to every song's right-click menu.".into()),
                        ("Tonebox.addButton(label, () => ...)".into(), "Adds a button under Scripts in the top bar.".into()),
                        ("Tonebox.notify(text)".into(), "Shows a notice in Tonebox.".into()),
                        ("Tonebox.log(...) / console.log(...)".into(), "Writes to the output on the JavaScript tab.".into()),
                        ("Tonebox.setColor(name, colour) / resetColors()".into(), "Changes a Tonebox colour while the script runs.".into()),
                        ("Tonebox.onUnload(() => ...)".into(), "Runs before the script is stopped or run again; remove your listeners here.".into()),
                        ("Spicetify.Player, Spicetify.Platform, ...".into(), "Everything Spicetify extensions can use.".into()),
                    ];
                    for (k, v) in rows {
                        ui.horizontal(|ui| {
                            ui.add_space(pad);
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(k).font(mono(13.0)).color(text));
                                ui.label(egui::RichText::new(v).font(regular(13.0)).color(sub));
                            });
                        });
                        ui.add_space(8.0);
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        ui.label(egui::RichText::new("Colour names (now)").font(bold(16.0)).color(text));
                    });
                    ui.add_space(6.0);
                    for (k, _) in crate::spicetify::SPICE_KEYS {
                        let c = self.c(k);
                        ui.horizontal(|ui| {
                            ui.add_space(pad);
                            let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                            ui.painter().rect_filled(r, 4.0, c);
                            ui.painter().rect_stroke(r, 4.0, Stroke::new(1.0, with_alpha(sub, 0.5)), egui::StrokeKind::Inside);
                            let hex = format!("--spice-{k}: #{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
                            ui.label(egui::RichText::new(hex).font(mono(13.0)).color(text));
                        });
                    }
                }
            }
            ui.add_space(40.0);
        });
    }

}
