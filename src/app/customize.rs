use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum CssDialogChoice {
    Primary,
    Discard,
    Cancel,
}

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
            self.css_baseline = self.css_text.clone();
        }
        if first {
            self.refresh_snippets();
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

    /// Writes the editor's CSS to custom.css and applies it. Returns false (and keeps the error)
    /// when the write fails, so a pending confirmation can stay open.
    pub(super) fn save_css(&mut self) -> bool {
        let _ = std::fs::create_dir_all(custom::dir());
        match std::fs::write(custom::css_path(), &self.css_text) {
            Ok(()) => {
                self.css_saved = self.css_text.clone();
                self.css_baseline = self.css_text.clone();
                self.css_snippet = None;
                self.css_error = None;
                self.theme_stamp = None;
                self.restyle = true;
                self.notify("CSS saved and applied");
                true
            }
            Err(e) => {
                let msg = format!("Couldn't save custom.css: {e}");
                self.css_error = Some(msg.clone());
                self.notify(msg);
                false
            }
        }
    }

    /// Saves the editor's CSS as a named snippet and applies it as the active custom.css.
    /// Returns false (and keeps the error) when either write fails, so a pending dialog can stay open.
    fn save_snippet_and_apply(&mut self, name: &str) -> bool {
        match custom::write_snippet(name, &self.css_text) {
            Ok(saved) => {
                let _ = std::fs::create_dir_all(custom::dir());
                match std::fs::write(custom::css_path(), &self.css_text) {
                    Ok(()) => {
                        self.css_saved = self.css_text.clone();
                        self.css_baseline = self.css_text.clone();
                        self.css_snippet = Some(saved.clone());
                        self.css_name = saved.clone();
                        self.css_error = None;
                        self.theme_stamp = None;
                        self.restyle = true;
                        self.refresh_snippets();
                        self.notify(format!("Saved snippet \"{saved}\" and applied it"));
                        true
                    }
                    Err(e) => {
                        self.set_css_error(format!("Couldn't save custom.css: {e}"));
                        self.refresh_snippets();
                        false
                    }
                }
            }
            Err(e) => {
                self.set_css_error(e);
                self.refresh_snippets();
                false
            }
        }
    }

    /// True when the editor text differs from what was last loaded or saved.
    pub(super) fn css_unsaved(&self) -> bool {
        self.css_text != self.css_baseline
    }

    pub(super) fn refresh_snippets(&mut self) {
        self.css_snippets = custom::list_snippets();
        self.css_snippets_stamp = custom::snippets_stamp();
    }

    fn set_css_error(&mut self, msg: String) {
        self.css_error = Some(msg.clone());
        self.notify(msg);
    }

    fn discard_css_edits(&mut self) {
        self.css_text = self.css_saved.clone();
        self.css_baseline = self.css_saved.clone();
        self.css_snippet = None;
        self.css_error = None;
    }

    fn load_snippet_text(&mut self, name: &str, text: String) {
        self.css_text = text.clone();
        self.css_baseline = text;
        self.css_snippet = Some(name.to_string());
        self.css_name = name.to_string();
        self.css_error = None;
        self.notify(format!("Loaded snippet \"{name}\""));
    }

    fn ask_load_snippet(&mut self, name: &str) {
        // Read first: a broken or missing file must never cost the editor's text.
        match custom::read_snippet(name) {
            Ok(text) => {
                if self.css_unsaved() {
                    self.css_prompt = Some(CssPrompt::Unsaved(CssAction::LoadSnippet { name: name.to_string(), text }));
                } else {
                    self.load_snippet_text(name, text);
                }
            }
            Err(e) => {
                self.set_css_error(e);
                self.refresh_snippets();
            }
        }
    }

    fn ask_save_snippet(&mut self) {
        let name = match custom::validate_snippet_name(&self.css_name) {
            Ok(name) => name,
            Err(e) => {
                self.set_css_error(e);
                return;
            }
        };
        if custom::find_snippet_in(&custom::snippets_dir(), &name).is_some() {
            self.css_error = None;
            self.css_prompt = Some(CssPrompt::Overwrite(name));
        } else {
            self.write_snippet_now(&name);
        }
    }

    fn write_snippet_now(&mut self, name: &str) {
        match custom::write_snippet(name, &self.css_text) {
            Ok(saved) => {
                self.css_baseline = self.css_text.clone();
                self.css_snippet = Some(saved.clone());
                self.css_name = saved.clone();
                self.css_error = None;
                self.refresh_snippets();
                self.notify(format!("Saved snippet \"{saved}\""));
            }
            Err(e) => {
                self.set_css_error(e);
                self.refresh_snippets();
            }
        }
    }

    fn ask_delete_snippet(&mut self, name: &str) {
        if self.css_unsaved() {
            self.css_prompt = Some(CssPrompt::Unsaved(CssAction::DeleteSnippet(name.to_string())));
        } else {
            self.css_error = None;
            self.css_prompt = Some(CssPrompt::Delete(name.to_string()));
        }
    }

    fn delete_snippet_now(&mut self, name: &str) {
        match custom::delete_snippet(name) {
            Ok(()) => {
                if self.css_snippet.as_deref().is_some_and(|n| n.to_lowercase() == name.to_lowercase()) {
                    self.css_snippet = None;
                    self.css_baseline = self.css_saved.clone();
                    if self.css_name.to_lowercase() == name.to_lowercase() {
                        self.css_name.clear();
                    }
                }
                self.css_error = None;
                self.refresh_snippets();
                self.notify(format!("Deleted snippet \"{name}\""));
            }
            Err(e) => {
                self.set_css_error(e);
                self.refresh_snippets();
            }
        }
    }

    fn request_css_action(&mut self, action: CssAction) {
        if self.css_unsaved() {
            self.css_prompt = Some(CssPrompt::Unsaved(action));
        } else {
            self.finish_css_action(action, None);
        }
    }

    fn finish_css_action(&mut self, action: CssAction, ctx: Option<&egui::Context>) {
        match action {
            CssAction::Navigate(r) => self.go_now(r),
            CssAction::SwitchTab(i) => self.custom_tab = i,
            CssAction::LoadSnippet { name, text } => self.load_snippet_text(&name, text),
            CssAction::DeleteSnippet(name) => {
                self.css_error = None;
                self.css_prompt = Some(CssPrompt::Delete(name));
            }
            CssAction::ReplaceText(text) => {
                self.css_text = text;
                self.css_snippet = None;
                self.css_error = None;
            }
            CssAction::CloseWindow => {
                if let Some(ctx) = ctx {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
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
        let stamp = custom::snippets_stamp();
        if stamp != self.css_snippets_stamp {
            self.css_snippets = custom::list_snippets();
            self.css_snippets_stamp = stamp;
        }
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
                    if chip(ui, label, self.custom_tab == i as u8, el, text, text).clicked() && self.custom_tab != i as u8 {
                        if self.custom_tab == 0 && self.css_unsaved() {
                            self.css_prompt = Some(CssPrompt::Unsaved(CssAction::SwitchTab(i as u8)));
                        } else {
                            self.custom_tab = i as u8;
                        }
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
                    let unsaved = self.css_unsaved();
                    let mut save_clicked = false;
                    let mut example_clicked = false;
                    let mut snippet_save = false;
                    let mut load_req: Option<String> = None;
                    let mut delete_req: Option<String> = None;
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
                            save_clicked = true;
                        }
                        if unsaved {
                            ui.label(egui::RichText::new("● Unsaved changes").font(bold(13.0)).color(accent));
                        }
                        if ui.add_enabled(unsaved, egui::Button::new("Undo changes").frame(false)).clicked() {
                            self.css_text = self.css_baseline.clone();
                            self.css_error = None;
                        }
                        if ui.add(egui::Button::new("Insert example").frame(false)).clicked() {
                            example_clicked = true;
                        }
                    });
                    if save_clicked {
                        self.save_css();
                    }
                    if example_clicked {
                        self.request_css_action(CssAction::ReplaceText(custom::CSS_EXAMPLE.to_string()));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        ui.label(egui::RichText::new("Saved stylesheets").font(bold(14.0)).color(text));
                        if let Some(name) = &self.css_snippet {
                            ui.label(egui::RichText::new(format!("Current: {name}")).font(regular(12.0)).color(sub));
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.add_space(pad);
                        let field_w = (w - 365.0).clamp(140.0, 260.0);
                        let field = ui.add(egui::TextEdit::singleline(&mut self.css_name).hint_text("Snippet name (spaces and emoji are fine)").font(regular(13.0)).desired_width(field_w));
                        if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            snippet_save = true;
                        }
                        if ui.add(egui::Button::new(egui::RichText::new("Save snippet").font(bold(13.0)).color(on(accent))).fill(accent).corner_radius(14)).clicked() {
                            snippet_save = true;
                        }
                        let count = self.css_snippets.len();
                        let selected = if count == 0 { "No saved stylesheets".to_string() } else { format!("Saved stylesheets ({count})") };
                        egui::ComboBox::from_id_salt("css-snippets")
                            .selected_text(selected)
                            .width(250.0)
                            .show_ui(ui, |ui| {
                                ui.set_min_width(250.0);
                                if self.css_snippets.is_empty() {
                                    ui.label(egui::RichText::new("No saved stylesheets yet. Name your CSS and click Save snippet to keep it.").font(regular(12.0)).color(sub));
                                } else {
                                    for name in self.css_snippets.clone() {
                                        let current = self.css_snippet.as_deref().is_some_and(|n| n.to_lowercase() == name.to_lowercase());
                                        ui.horizontal(|ui| {
                                            ui.label(egui::RichText::new(&name).font(bold(13.0)).color(text));
                                            if current {
                                                ui.label(egui::RichText::new("Current").font(regular(11.0)).color(sub));
                                            }
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if ui.add(egui::Button::new(egui::RichText::new("Delete").font(regular(13.0)).color(err)).frame(false)).on_hover_text("Delete this saved stylesheet").clicked() {
                                                    delete_req = Some(name.clone());
                                                }
                                                if ui.add(egui::Button::new(egui::RichText::new("Load").font(bold(13.0)).color(accent)).frame(false)).on_hover_text("Load this stylesheet into the editor").clicked() {
                                                    load_req = Some(name.clone());
                                                }
                                            });
                                        });
                                    }
                                }
                            });
                    });
                    if snippet_save {
                        self.ask_save_snippet();
                    }
                    if let Some(e) = self.css_error.clone() {
                        ui.horizontal(|ui| {
                            ui.add_space(pad);
                            ui.label(egui::RichText::new(e).font(regular(12.0)).color(err));
                        });
                    }
                    if let Some(name) = load_req {
                        self.ask_load_snippet(&name);
                    }
                    if let Some(name) = delete_req {
                        self.ask_delete_snippet(&name);
                    }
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

    /// The CSS editor's questions, drawn over the window: unsaved changes (save / don't save /
    /// cancel), overwriting a saved stylesheet, and deleting one. Escape or a click outside cancels.
    pub(super) fn customize_dialog(&mut self, ctx: &egui::Context) {
        let Some(prompt) = self.css_prompt.clone() else { return };
        let text = self.c("text");
        let sub = self.c("subtext");
        let card = self.c("main-elevated");
        let accent = self.c("button");
        let danger = self.c("notification-error");
        let radius = self.card_radius();
        let error = self.css_error.clone();
        let mut draft_name = self.css_name.clone();
        let mut name_edited = false;
        let mut primary = false;
        let mut discard = false;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("tonebox-css-prompt"))
            .frame(Frame::new().fill(card).corner_radius(radius).inner_margin(Margin::same(24)))
            .show(ctx, |ui| {
                ui.set_width(440.0);
                match &prompt {
                    CssPrompt::Unsaved(_) => {
                        ui.label(egui::RichText::new("Unsaved CSS changes").font(bold(20.0)).color(text));
                        ui.add_space(8.0);
                        let target = custom::validate_snippet_name(&draft_name).ok();
                        let message = match &target {
                            Some(name) => format!("Your CSS has changes that aren't saved. Save them to \"{name}.css\" before you continue, or discard them?"),
                            None => "Your CSS has changes that aren't saved. Give the snippet a name below to save them, or discard them?".to_string(),
                        };
                        ui.add(egui::Label::new(egui::RichText::new(message).font(regular(14.0)).color(sub)).wrap());
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("Snippet name").font(regular(12.0)).color(sub));
                        ui.add_space(4.0);
                        let field = ui.add(egui::TextEdit::singleline(&mut draft_name).hint_text("Snippet name (spaces and emoji are fine)").font(regular(13.0)).desired_width(ui.available_width()));
                        if field.changed() {
                            name_edited = true;
                        }
                        if let Some(e) = &error {
                            ui.add_space(8.0);
                            ui.add(egui::Label::new(egui::RichText::new(e).font(regular(13.0)).color(danger)).wrap());
                        }
                        ui.add_space(20.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let main = egui::Button::new(egui::RichText::new("Save and apply").font(bold(14.0)).color(on(accent))).fill(accent).corner_radius(16).min_size(vec2(0.0, 32.0));
                            if ui.add(main).clicked() {
                                primary = true;
                            }
                            if ui.add(egui::Button::new(egui::RichText::new("Don't save").font(bold(14.0)).color(danger)).frame(false).min_size(vec2(0.0, 32.0))).clicked() {
                                discard = true;
                            }
                            if ui.add(egui::Button::new(egui::RichText::new("Cancel").font(bold(14.0)).color(text)).frame(false).min_size(vec2(0.0, 32.0))).clicked() {
                                cancel = true;
                            }
                        });
                    }
                    CssPrompt::Overwrite(name) => {
                        ui.label(egui::RichText::new("Overwrite saved stylesheet?").font(bold(20.0)).color(text));
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(egui::RichText::new(format!("A snippet named \"{name}\" already exists. Replace it with the CSS in the editor?")).font(regular(14.0)).color(sub)).wrap());
                        if let Some(e) = &error {
                            ui.add_space(8.0);
                            ui.add(egui::Label::new(egui::RichText::new(e).font(regular(13.0)).color(danger)).wrap());
                        }
                        ui.add_space(20.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let main = egui::Button::new(egui::RichText::new("Overwrite").font(bold(14.0)).color(on(accent))).fill(accent).corner_radius(16).min_size(vec2(0.0, 32.0));
                            if ui.add(main).clicked() {
                                primary = true;
                            }
                            if ui.add(egui::Button::new(egui::RichText::new("Cancel").font(bold(14.0)).color(text)).frame(false).min_size(vec2(0.0, 32.0))).clicked() {
                                cancel = true;
                            }
                        });
                    }
                    CssPrompt::Delete(name) => {
                        ui.label(egui::RichText::new("Delete saved stylesheet?").font(bold(20.0)).color(text));
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(egui::RichText::new(format!("\"{name}\" will be removed from the snippets folder. This can't be undone.")).font(regular(14.0)).color(sub)).wrap());
                        if let Some(e) = &error {
                            ui.add_space(8.0);
                            ui.add(egui::Label::new(egui::RichText::new(e).font(regular(13.0)).color(danger)).wrap());
                        }
                        ui.add_space(20.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let main = egui::Button::new(egui::RichText::new("Delete").font(bold(14.0)).color(on(danger))).fill(danger).corner_radius(16).min_size(vec2(0.0, 32.0));
                            if ui.add(main).clicked() {
                                primary = true;
                            }
                            if ui.add(egui::Button::new(egui::RichText::new("Cancel").font(bold(14.0)).color(text)).frame(false).min_size(vec2(0.0, 32.0))).clicked() {
                                cancel = true;
                            }
                        });
                    }
                }
            });
        let closed = modal.should_close();
        if matches!(prompt, CssPrompt::Unsaved(_)) {
            self.css_name = draft_name;
            if name_edited {
                self.css_error = None;
            }
        }
        let choice = if primary {
            Some(CssDialogChoice::Primary)
        } else if discard {
            Some(CssDialogChoice::Discard)
        } else if cancel || closed {
            Some(CssDialogChoice::Cancel)
        } else {
            None
        };
        if let Some(choice) = choice {
            self.resolve_css_dialog(prompt, choice, Some(ctx));
        }
    }

    /// Applies the answer to an open CSS dialog. Escape/outside click reaches this as Cancel, so it
    /// only closes the question and never changes the editor's text or the route.
    fn resolve_css_dialog(&mut self, prompt: CssPrompt, choice: CssDialogChoice, ctx: Option<&egui::Context>) {
        match prompt {
            CssPrompt::Unsaved(action) => match choice {
                CssDialogChoice::Primary => match custom::validate_snippet_name(&self.css_name) {
                    Ok(name) => {
                        if self.save_snippet_and_apply(&name) {
                            self.css_prompt = None;
                            self.finish_css_action(action, ctx);
                        }
                    }
                    Err(e) => self.set_css_error(e),
                },
                CssDialogChoice::Discard => {
                    self.css_prompt = None;
                    self.discard_css_edits();
                    self.finish_css_action(action, ctx);
                }
                CssDialogChoice::Cancel => {
                    self.css_prompt = None;
                    self.css_error = None;
                }
            },
            CssPrompt::Overwrite(name) => match choice {
                CssDialogChoice::Primary => {
                    self.css_prompt = None;
                    self.write_snippet_now(&name);
                }
                CssDialogChoice::Cancel | CssDialogChoice::Discard => {
                    self.css_prompt = None;
                    self.css_error = None;
                }
            },
            CssPrompt::Delete(name) => match choice {
                CssDialogChoice::Primary => {
                    self.css_prompt = None;
                    self.delete_snippet_now(&name);
                }
                CssDialogChoice::Cancel | CssDialogChoice::Discard => {
                    self.css_prompt = None;
                    self.css_error = None;
                }
            },
        }
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_starts_at_the_loaded_snippet_or_active_css_and_tracks_edits() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}".into();
        assert!(!app.css_unsaved(), "matching the active CSS is clean");

        app.css_text.push_str("\n/* edit */");
        assert!(app.css_unsaved(), "an edit makes it dirty");

        // Loading a snippet makes the snippet the new clean baseline.
        app.load_snippet_text("Midnight Rose 🌙", "body{color:purple}".into());
        assert!(!app.css_unsaved());
        assert_eq!(app.css_snippet.as_deref(), Some("Midnight Rose 🌙"));
        assert_eq!(app.css_name, "Midnight Rose 🌙");
        app.css_text.push_str(" ");
        assert!(app.css_unsaved(), "edits after loading a snippet are dirty again");
    }

    #[test]
    fn leaving_the_css_tab_or_page_with_edits_waits_for_the_answer() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.route = Route::Customize;
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}\n/* unsaved */".into();

        app.request_css_action(CssAction::SwitchTab(1));
        assert_eq!(app.css_prompt, Some(CssPrompt::Unsaved(CssAction::SwitchTab(1))));
        assert_eq!(app.custom_tab, 0, "the tab does not change before the answer");

        app.css_prompt = None;
        app.route = Route::Customize;
        app.go(Route::Home);
        assert_eq!(app.route, Route::Customize, "the page does not change before the answer");
        assert!(matches!(app.css_prompt, Some(CssPrompt::Unsaved(CssAction::Navigate(Route::Home)))));

        // Cancel keeps the text and stays on the page and tab.
        let prompt = app.css_prompt.clone().unwrap();
        app.resolve_css_dialog(prompt, CssDialogChoice::Cancel, None);
        assert!(app.css_unsaved());
        assert_eq!(app.route, Route::Customize);
        assert_eq!(app.custom_tab, 0);
        assert!(app.css_prompt.is_none());
    }

    #[test]
    fn discarding_clears_the_edit_before_navigating_or_loading_a_snippet() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.route = Route::Customize;
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}\n/* unsaved */".into();

        app.go(Route::Home);
        let prompt = app.css_prompt.clone().unwrap();
        app.resolve_css_dialog(prompt, CssDialogChoice::Discard, None);
        assert_eq!(app.route, Route::Home, "the waiting route runs after Discard");
        assert_eq!(app.css_text, "body{color:red}", "the discarded edit is gone");
        assert!(!app.css_unsaved());

        // Loading another snippet after discarding replaces the editor text with that snippet.
        app.route = Route::Customize;
        app.css_text.push_str("\n/* another edit */");
        let action = CssAction::LoadSnippet { name: "Ocean".into(), text: "body{color:blue}".into() };
        app.request_css_action(action);
        assert!(app.css_prompt.is_some());
        let prompt = app.css_prompt.clone().unwrap();
        app.resolve_css_dialog(prompt, CssDialogChoice::Discard, None);
        assert_eq!(app.css_text, "body{color:blue}");
        assert_eq!(app.css_baseline, "body{color:blue}");
        assert_eq!(app.css_snippet.as_deref(), Some("Ocean"));
        assert!(!app.css_unsaved());
    }

    #[test]
    fn deleting_with_unsaved_edits_asks_about_the_edits_before_the_delete_question() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}\n/* edit */".into();
        app.ask_delete_snippet("Ocean Breeze");
        assert_eq!(app.css_prompt, Some(CssPrompt::Unsaved(CssAction::DeleteSnippet("Ocean Breeze".into()))));

        // Discarding the edit first leads to the normal delete confirmation, not an instant delete.
        let prompt = app.css_prompt.clone().unwrap();
        app.resolve_css_dialog(prompt, CssDialogChoice::Discard, None);
        assert_eq!(app.css_prompt, Some(CssPrompt::Delete("Ocean Breeze".into())));
        assert_eq!(app.css_text, "body{color:red}");
    }

    #[test]
    fn overwrite_and_delete_only_apply_on_the_primary_choice() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}".into();

        // Cancel on the overwrite question keeps the draft name and leaves the editor alone.
        app.css_name = "Midnight Rose 🌙".into();
        app.css_prompt = Some(CssPrompt::Overwrite("Midnight Rose 🌙".into()));
        let prompt = app.css_prompt.clone().unwrap();
        app.resolve_css_dialog(prompt, CssDialogChoice::Cancel, None);
        assert!(app.css_prompt.is_none());
        assert_eq!(app.css_name, "Midnight Rose 🌙");
        assert_eq!(app.css_text, "body{color:red}");

        // Cancel on the delete question deletes nothing and keeps the loaded name.
        app.css_snippet = Some("Midnight Rose 🌙".into());
        app.css_prompt = Some(CssPrompt::Delete("Midnight Rose 🌙".into()));
        let prompt = app.css_prompt.clone().unwrap();
        app.resolve_css_dialog(prompt, CssDialogChoice::Cancel, None);
        assert!(app.css_prompt.is_none());
        assert_eq!(app.css_snippet.as_deref(), Some("Midnight Rose 🌙"));
    }

    #[test]
    fn the_unsaved_dialog_cancels_on_escape_and_keeps_the_text() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.route = Route::Customize;
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}\n/* keep me */".into();
        app.css_prompt = Some(CssPrompt::Unsaved(CssAction::CloseWindow));

        let escape = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut time = 0.0;
        let mut frame = |events: Vec<egui::Event>| {
            time += 0.1;
            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 760.0)));
            raw.time = Some(time);
            raw.events = events;
            ctx.run_ui(raw, |_ui| app.customize_dialog(&ctx))
        };
        let _ = frame(vec![]);
        let out = frame(vec![]);
        let mut labels = Vec::new();
        for clipped in &out.shapes {
            collect_texts(&clipped.shape, &mut labels);
        }
        assert!(labels.iter().any(|t| t == "Unsaved CSS changes"), "labels: {labels:?}");
        assert!(labels.iter().any(|t| t == "Save and apply"), "labels: {labels:?}");
        assert!(labels.iter().any(|t| t == "Don't save"), "labels: {labels:?}");
        assert!(labels.iter().any(|t| t == "Cancel"), "labels: {labels:?}");

        // Escape cancels: the dialog closes, the editor text stays, and the route is unchanged.
        let _ = frame(vec![escape]);
        assert!(app.css_prompt.is_none());
        assert_eq!(app.css_text, "body{color:red}\n/* keep me */");
        assert_eq!(app.route, Route::Customize);
    }

    #[test]
    fn unsaved_dialog_names_the_snippet_file_or_asks_for_a_name() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}\n/* edit */".into();
        app.css_snippet = Some("Midnight Rose".into());
        app.css_name = "Midnight Rose".into();
        app.css_prompt = Some(CssPrompt::Unsaved(CssAction::CloseWindow));

        let _ = dialog_labels(&ctx, &mut app, 0.1, vec![]);
        let labels = dialog_labels(&ctx, &mut app, 0.2, vec![]);
        assert!(labels.iter().any(|t| t.contains("Midnight Rose.css")), "labels: {labels:?}");
        assert!(labels.iter().any(|t| t == "Snippet name"), "labels: {labels:?}");

        // Without a snippet name the text must not mention a wrong file name.
        app.css_snippet = None;
        app.css_name.clear();
        let _ = dialog_labels(&ctx, &mut app, 0.3, vec![]);
        let labels = dialog_labels(&ctx, &mut app, 0.4, vec![]);
        assert!(labels.iter().any(|t| t.contains("Give the snippet a name below")), "labels: {labels:?}");
        assert!(!labels.iter().any(|t| t.contains("custom.css") || t.contains("Midnight Rose.css")), "labels: {labels:?}");
    }

    #[test]
    fn save_and_apply_without_a_valid_name_keeps_the_dialog_and_the_edits() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.route = Route::Customize;
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}\n/* edit */".into();
        app.css_prompt = Some(CssPrompt::Unsaved(CssAction::Navigate(Route::Home)));

        // No name: the save must not silently proceed and navigate away.
        app.resolve_css_dialog(CssPrompt::Unsaved(CssAction::Navigate(Route::Home)), CssDialogChoice::Primary, None);
        assert_eq!(app.route, Route::Customize);
        assert!(matches!(app.css_prompt, Some(CssPrompt::Unsaved(CssAction::Navigate(Route::Home)))));
        assert!(app.css_unsaved());
        assert!(app.css_error.as_deref().is_some_and(|e| e.contains("Give the snippet a name")), "error: {:?}", app.css_error);

        // Invalid name: same thing, with the existing name validation message.
        app.css_name = "bad/name".into();
        app.resolve_css_dialog(CssPrompt::Unsaved(CssAction::Navigate(Route::Home)), CssDialogChoice::Primary, None);
        assert_eq!(app.route, Route::Customize);
        assert!(matches!(app.css_prompt, Some(CssPrompt::Unsaved(CssAction::Navigate(Route::Home)))));
        assert!(app.css_unsaved());
        assert!(app.css_error.as_deref().is_some_and(|e| e.contains("can't contain")), "error: {:?}", app.css_error);
    }

    #[test]
    fn edits_from_a_failed_save_still_trigger_the_unsaved_check_before_loading() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.css_saved = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_text = "body{color:red}\n/* edit */".into();
        app.css_name.clear();
        app.resolve_css_dialog(CssPrompt::Unsaved(CssAction::Navigate(Route::Home)), CssDialogChoice::Primary, None);
        assert!(app.css_error.is_some());
        assert!(app.css_unsaved(), "the failed save leaves the edit dirty");

        // Going back and loading another snippet must ask about those edits first.
        app.resolve_css_dialog(CssPrompt::Unsaved(CssAction::Navigate(Route::Home)), CssDialogChoice::Cancel, None);
        assert!(app.css_unsaved());
        let action = CssAction::LoadSnippet { name: "Other".into(), text: "body{color:blue}".into() };
        app.request_css_action(action.clone());
        assert_eq!(app.css_prompt, Some(CssPrompt::Unsaved(action)));
        assert_eq!(app.css_text, "body{color:red}\n/* edit */", "the load waits for the answer");
    }

    #[test]
    fn a_failed_snippet_name_keeps_the_dialog_closed_and_shows_an_error() {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        app.css_text = "body{color:red}".into();
        app.css_baseline = "body{color:red}".into();
        app.css_name = "bad/name".into();
        app.ask_save_snippet();
        assert!(app.css_prompt.is_none(), "an invalid name never asks to overwrite");
        assert!(app.css_error.as_deref().is_some_and(|e| e.contains("can't contain")), "error: {:?}", app.css_error);
    }

    fn dialog_labels(ctx: &egui::Context, app: &mut TonApp, time: f64, events: Vec<egui::Event>) -> Vec<String> {
        let mut raw = egui::RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 760.0)));
        raw.time = Some(time);
        raw.events = events;
        let out = ctx.run_ui(raw, |_ui| app.customize_dialog(ctx));
        let mut labels = Vec::new();
        for clipped in &out.shapes {
            collect_texts(&clipped.shape, &mut labels);
        }
        labels
    }

    fn collect_texts(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => {
                for s in v {
                    collect_texts(s, out);
                }
            }
            _ => {}
        }
    }
}
