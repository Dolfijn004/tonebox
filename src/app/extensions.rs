use super::*;

impl TonApp {
    /// Asks Spotify's own page what the Marketplace installed there, so a file that went missing can
    /// be put back from the link the Marketplace used.
    pub(super) fn ask_marketplace_urls(&mut self, ctx: egui::Context) {
        let port = self.port;
        let slot = self.mp_urls.clone();
        std::thread::spawn(move || {
            let text = engine::eval_page(port, extensions::MARKETPLACE_JS).unwrap_or_default();
            let map = serde_json::from_str::<serde_json::Value>(&text).map(|v| extensions::urls_from_export(&v)).unwrap_or_default();
            if !map.is_empty() {
                *slot.lock().unwrap() = Some(map);
            }
            ctx.request_repaint();
        });
    }

    /// Puts an extension's file back, then adds it to Spicetify. Tonebox's own file wins when it
    /// carries one; otherwise the link the Marketplace used is downloaded.
    pub(super) fn install_extension(&mut self, file: String, url: Option<String>, ctx: egui::Context) {
        if self.ext_busy.swap(true, Ordering::SeqCst) {
            return;
        }
        self.notify(format!("Installing {file}…"));
        let busy = self.ext_busy.clone();
        let done = self.ext_done.clone();
        std::thread::spawn(move || {
            let res = match extensions::bundled(&file) {
                Some(js) => extensions::install(&extensions::dir(), &file, js).map(|_| ()),
                None => match url {
                    Some(url) => extensions::download(&url).and_then(|js| extensions::install(&extensions::dir(), &file, &js).map(|_| ())),
                    None => Err("Tonebox has no link for this one".to_string()),
                },
            };
            // The reason a file did not arrive belongs in the log, next to the apply that follows it.
            if let Err(e) = &res {
                crate::logger::error(&format!("{file} was not installed: {e}"));
            }
            *done.lock().unwrap() = Some((file, res));
            busy.store(false, Ordering::SeqCst);
            ctx.request_repaint();
        });
    }

    /// Takes an extension out of Spicetify's list, and deletes its file only when Tonebox could put
    /// that file back (its own copy, or the Marketplace's link). A file Tonebox cannot restore stays
    /// where it is, so Remove never throws away an extension for good.
    pub(super) fn remove_extension(&mut self, file: String, url: Option<String>) {
        let recoverable = extensions::bundled(&file).is_some() || url.is_some();
        if recoverable {
            match extensions::remove(&extensions::dir(), &file) {
                Ok(true) => crate::logger::info(&format!("{file} deleted from {}", extensions::dir().display())),
                Ok(false) => crate::logger::info(&format!("{file} had no file in {}: taking it out of Spicetify's list only", extensions::dir().display())),
                Err(e) => {
                    crate::logger::error(&format!("{file} was not removed: {e}"));
                    self.notify(format!("Could not remove {file}: {e}"));
                    return;
                }
            }
        } else {
            // Stock files live in Spicetify's own install folder, not in the folder Tonebox writes to.
            let p = extensions::dir().join(&file);
            if p.exists() {
                crate::logger::info(&format!("{file} stays at {}: Tonebox has no copy to put it back", p.display()));
            } else {
                crate::logger::info(&format!("{file}: taken out of Spicetify's list, its file is left where Spicetify keeps it"));
            }
        }
        self.notify(format!("Removing {file}…"));
        self.reload_setup();
        self.run_cli(extensions::change_steps(&file, false), "Taking it out of Spotify");
    }

    /// The Extensions page: every extension Tonebox knows, grouped by what it needs from the
    /// person, with an English summary, its real state and the one action that helps.
    pub(super) fn extensions_page(&mut self, ui: &mut Ui) {
        // A download that finished goes into Spicetify's list at once.
        let downloaded = self.ext_done.lock().unwrap().take();
        if let Some((file, res)) = downloaded {
            match res {
                Ok(()) => {
                    crate::logger::info(&format!("{file} installed into {}", extensions::dir().display()));
                    self.reload_setup();
                    self.mp_asked = false;
                    self.run_cli(extensions::change_steps(&file, true), &format!("Adding {file} to Spotify"));
                }
                Err(e) => self.notify(format!("{file} was not installed: {e}")),
            }
        }
        let text = self.c("text");
        let sub = self.c("subtext");
        let card = with_alpha(self.c("main-elevated"), 0.55);
        let accent = self.c("accent");
        let error = self.c("notification-error");
        self.header_gradient(ui, accent, 220.0);
        egui::ScrollArea::vertical().id_salt("extensions").auto_shrink([false, false]).show(ui, |ui| {
            let pad = content_pad(ui.available_width());
            let inner_w = (ui.available_width() - pad * 2.0).max(320.0);
            ui.add_space(30.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    // Leave room for the Themes pill on the right, so the title and subtitle
                    // wrap inside the panel instead of widening the scroll area.
                    ui.set_max_width((inner_w - 96.0).min(640.0).max(180.0));
                    ui.label(egui::RichText::new("Extensions").font(bold(46.0)).color(text));
                    ui.add(egui::Label::new(egui::RichText::new("Spicetify extensions run inside Spotify's engine, the hidden page Tonebox drives. A row says installed only when its file is really there; Tonebox puts it back or takes it out for you.").font(regular(14.0)).color(sub)).wrap());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill(ui, "Themes", Color32::TRANSPARENT, text, Some(sub)).clicked() {
                        self.go(Route::Spicetify);
                    }
                });
            });
            ui.add_space(18.0);

            let live: Vec<String> = self.info.as_ref().map(|i| i.extensions.clone()).unwrap_or_default();
            let urls = self.mp_urls.lock().unwrap().clone().unwrap_or_default();
            if !self.mp_asked {
                self.mp_asked = true;
                self.ask_marketplace_urls(ui.ctx().clone());
            }
            let rows = extensions::rows(&self.setup, &live, &urls);
            let on_count = rows.iter().filter(|r| r.installed() && r.enabled).count();
            let off = rows.iter().filter(|r| r.installed() && !r.enabled).count();
            let missing = rows.iter().filter(|r| !r.installed()).count();
            ui.horizontal(|ui| {
                ui.add_space(pad);
                for (n, label, colour) in [(on_count, "on in Spotify", accent), (off, "installed, off", text), (missing, "not installed", if missing > 0 { error } else { text })] {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(n.to_string()).font(bold(24.0)).color(colour));
                        ui.label(egui::RichText::new(label).font(regular(12.0)).color(sub));
                    });
                    ui.add_space(28.0);
                }
            });
            ui.add_space(20.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(pad);
                let cli = self.setup.cli.is_some();
                if pill(ui, if self.cli_busy.load(Ordering::SeqCst) { "Working…" } else { "Apply changes to Spotify" }, self.c("button"), on(self.c("button")), None)
                    .on_hover_text("Runs `spicetify apply`. Spotify uses the change the next time it starts; it does not restart by itself.")
                    .clicked()
                {
                    self.run_cli(vec![extensions::apply_command()], "spicetify apply");
                }
                if self.engine_broken.is_some() {
                    let busy = self.cli_busy.load(Ordering::SeqCst);
                    if pill(ui, if busy { "Repairing…" } else { "Repair Spicetify" }, error, on(error), None)
                        .on_hover_text("Spotify's page is broken after spicetify apply. Puts Spicetify's own files back, takes a fresh backup and patches Spotify once more. Spotify closes for a moment.")
                        .clicked()
                        && !busy
                    {
                        self.repair_engine();
                    }
                }
                if pill(ui, "Show Spotify's engine window", Color32::TRANSPARENT, text, Some(sub)).on_hover_text("For settings that only exist inside Spotify.").clicked() {
                    self.show_engine();
                }
                if pill(ui, "Hide it again", Color32::TRANSPARENT, text, Some(sub)).clicked() {
                    self.hide_engine();
                }
                if !cli {
                    ui.label(egui::RichText::new("Spicetify's command was not found, so extensions cannot be switched.").font(regular(12.0)).color(error));
                }
            });
            ui.add_space(22.0);

            let ext_busy = self.ext_busy.load(Ordering::SeqCst);
            let mut toggles: Vec<(String, bool)> = vec![];
            let mut install: Option<(String, Option<String>)> = None;
            let mut remove: Option<(String, Option<String>)> = None;
            let groups: [(&str, fn(&extensions::Row) -> bool); 4] = [
                ("Needs a file", |r| !r.installed()),
                ("Update available", |r| r.installed() && r.stale),
                ("On in Spotify", |r| r.installed() && !r.stale && r.enabled),
                ("Off", |r| r.installed() && !r.stale && !r.enabled),
            ];
            for (group, keep) in groups {
                let list: Vec<&extensions::Row> = rows.iter().filter(|r| keep(r)).collect();
                if list.is_empty() {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.label(egui::RichText::new(group).font(bold(16.0)).color(text));
                    ui.label(egui::RichText::new(list.len().to_string()).font(regular(12.0)).color(sub));
                });
                ui.add_space(6.0);
                for r in list {
                    let confirm = self.ext_confirm_remove.as_deref() == Some(r.file.as_str());
                    let (word, colour) = if !r.installed() {
                        ("Not installed", error)
                    } else if r.stale {
                        ("Installed · update ready", accent)
                    } else if r.state() == extensions::State::On {
                        ("Installed · on in Spotify", accent)
                    } else {
                        ("Installed · off in Spotify", sub)
                    };
                    Frame::NONE.inner_margin(Margin { left: pad as i8, right: 0, top: 0, bottom: 0 }).show(ui, |ui| {
                        Frame::new().fill(if !r.installed() { with_alpha(self.c("main-elevated"), 0.85) } else { card }).corner_radius(10).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
                            ui.set_width(inner_w - 32.0);
                            ui.horizontal(|ui| {
                                let (dot, _) = ui.allocate_exact_size(vec2(12.0, 38.0), Sense::hover());
                                ui.painter().circle_filled(dot.center(), 3.5, colour);
                                ui.add_space(2.0);
                                ui.vertical(|ui| {
                                    // The action pills (Update, Remove, switch) need about 240 px;
                                    // keep the text column left of them instead of sliding under.
                                    ui.set_max_width((inner_w - 290.0).max(140.0));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(egui::RichText::new(&r.title).font(bold(15.0)).color(text));
                                        ui.label(egui::RichText::new(r.origin.label()).font(regular(11.0)).color(with_alpha(sub, 0.9)));
                                        ui.label(egui::RichText::new(word).font(regular(11.0)).color(colour));
                                    });
                                    ui.add(egui::Label::new(egui::RichText::new(&r.summary).font(regular(13.0)).color(sub)).wrap());
                                    // Where the person switches it: on this row, inside Spotify, or
                                    // nowhere at all. A row never looks as if Tonebox could switch
                                    // something it cannot.
                                    let line = r.controls.line();
                                    let tint = if r.controls.is_here() { accent } else { with_alpha(sub, 0.85) };
                                    ui.add(egui::Label::new(egui::RichText::new(line).font(regular(12.0)).color(tint)).wrap());
                                    if let Some(note) = r.notice {
                                        ui.add_space(2.0);
                                        ui.add(egui::Label::new(egui::RichText::new(note).font(regular(12.0)).italics().color(with_alpha(text, 0.75))).wrap());
                                    }
                                    ui.label(egui::RichText::new(&r.file).font(mono(10.0)).color(with_alpha(sub, 0.55)));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if r.stale {
                                        let resp = pill(ui, if ext_busy { "Updating…" } else { "Update" }, accent, on(accent), None)
                                            .on_hover_text("Writes Tonebox's own version over this file and runs spicetify apply. Spotify uses the new file when it next starts.");
                                        if resp.clicked() && !ext_busy {
                                            install = Some((r.file.clone(), r.url.clone()));
                                        }
                                    }
                                    if r.installed() {
                                        let label = if confirm { "Click again: remove" } else { "Remove" };
                                        let fg = if confirm { error } else { text };
                                        if pill(ui, label, Color32::TRANSPARENT, fg, Some(sub))
                                            .on_hover_text("Takes it out of Spicetify's list and runs spicetify apply. Spotify uses it when it next starts. Its file is deleted only when Tonebox or the Marketplace can put it back.")
                                            .clicked()
                                        {
                                            remove = Some((r.file.clone(), r.url.clone()));
                                        }
                                    } else if r.fixable() {
                                        let label = if ext_busy { "Installing…" } else { "Install" };
                                        let resp = pill(ui, label, accent, on(accent), None);
                                        let resp = if r.bundled {
                                            resp.on_hover_text("Writes Tonebox's own file, adds it to Spicetify and runs spicetify apply. Spotify uses it when it next starts.")
                                        } else {
                                            resp.on_hover_text("Downloads it from the Marketplace link, adds it to Spicetify and runs spicetify apply. Spotify uses it when it next starts.")
                                        };
                                        if resp.clicked() && !ext_busy {
                                            install = Some((r.file.clone(), r.url.clone()));
                                        }
                                    } else {
                                        // Tonebox has neither a file nor a link, so a button that installs
                                        // would do nothing. This one opens where it can be installed.
                                        if pill(ui, "Open Marketplace", Color32::TRANSPARENT, text, Some(sub))
                                            .on_hover_text("Tonebox has no file or link for this one: the Marketplace in Spotify's window can install it")
                                            .clicked()
                                        {
                                            self.show_engine();
                                        }
                                    }
                                    if r.installed() {
                                        let can_toggle = self.setup.cli.is_some();
                                        if let Some(next) = switch(ui, r.enabled, can_toggle, accent, sub, "Turn on in Spicetify's config; Spotify picks it up when it next starts", "Turn off in Spicetify's config; Spotify picks it up when it next starts") {
                                            toggles.push((r.file.clone(), next));
                                        }
                                    }
                                });
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(14.0);
            }

            if !toggles.is_empty() {
                let mut cmds: Vec<Vec<String>> = vec![];
                for (file, is_on) in &toggles {
                    cmds.extend(extensions::change_steps(file, *is_on));
                }
                self.run_cli(cmds, "Updating Spicetify's extension list");
            }
            if let Some((file, url)) = install {
                let can = url.is_some() || extensions::bundled(&file).is_some();
                if can {
                    self.install_extension(file, url, ui.ctx().clone());
                } else {
                    crate::logger::warn(&format!("{file} was not installed: Tonebox has no file or link for it"));
                    self.notify("The Marketplace has this one: open it in Spotify's window and press Install there.");
                    self.show_engine();
                }
            }
            if let Some((file, url)) = remove {
                if self.ext_confirm_remove.as_deref() == Some(file.as_str()) {
                    self.ext_confirm_remove = None;
                    self.remove_extension(file, url);
                } else {
                    self.ext_confirm_remove = Some(file);
                }
            }

            ui.horizontal_wrapped(|ui| {
                ui.add_space(pad);
                let s = &mut self.settings;
                let a = ui.checkbox(&mut s.auto_start, "Start Spotify's engine by itself when Tonebox opens").changed();
                let b = ui.checkbox(&mut s.hide_engine, if cfg!(target_os = "windows") { "Keep Spotify's own window hidden" } else { "Keep Spotify's own window hidden (Windows only)" }).changed();
                let c = ui.checkbox(&mut s.quit_engine, "Close the engine when Tonebox closes").changed();
                let d = ui.checkbox(&mut s.lean_engine, "Lean engine (less RAM; its own window shows blank until you open it here)").changed();
                if a || b || c || d {
                    self.save_settings();
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.label(egui::RichText::new("Tonebox installs only the extension you press Install on yourself.").font(regular(12.0)).color(with_alpha(sub, 0.8)));
            });
            ui.add_space(40.0);
        });
    }

}
