use super::*;

impl TonApp {
    /// Spotify's "already added" question: add the songs anyway, only the new ones, or none.
    pub(super) fn dup_dialog(&mut self, ctx: &egui::Context) {
        let Some((playlist, uris, dups)) = self.dup_prompt.clone() else { return };
        let name = self.playlist_name(&playlist);
        let all = dups.len() >= uris.len();
        let fresh: Vec<String> = uris.iter().filter(|u| !dups.contains(u)).cloned().collect();
        let mut choice: Option<Vec<String>> = None;
        let mut close = false;
        let text = self.c("text");
        let sub = self.c("subtext");
        let card = self.c("main-elevated");
        let accent = self.c("button");
        let modal = egui::Modal::new(egui::Id::unique("tonebox-dup"))
            .frame(Frame::new().fill(card).corner_radius(self.card_radius()).inner_margin(Margin::same(24)))
            .show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(egui::RichText::new(if all { "Already added" } else { "Some already added" }).font(bold(20.0)).color(text));
                ui.add_space(8.0);
                let line = if all {
                    if uris.len() == 1 { format!("This song is already in your playlist \"{name}\".") } else { format!("These songs are already in your playlist \"{name}\".") }
                } else {
                    format!("{} of these {} songs are already in your playlist \"{name}\".", dups.len(), uris.len())
                };
                ui.label(egui::RichText::new(line).font(regular(14.0)).color(sub));
                ui.add_space(20.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let main = egui::Button::new(egui::RichText::new(if all { "Add anyway" } else { "Add all" }).font(bold(14.0)).color(on(accent))).fill(accent).corner_radius(16).min_size(vec2(0.0, 32.0));
                    if ui.add(main).clicked() {
                        choice = Some(uris.clone());
                    }
                    let second = if all { "Don't add" } else { "Add new ones" };
                    if ui.add(egui::Button::new(egui::RichText::new(second).font(bold(14.0)).color(text)).frame(false).min_size(vec2(0.0, 32.0))).clicked() {
                        if all { close = true } else { choice = Some(fresh.clone()) }
                    }
                });
            });
        if let Some(list) = choice {
            self.add_songs(&playlist, &name, list, false);
            close = true;
        }
        if close || modal.should_close() {
            self.dup_prompt = None;
        }
    }

    pub(super) fn update_dialog(&mut self, ctx: &egui::Context) {
        if !self.update_dialog_open {
            return;
        }
        let Some(rel) = self.update_available.clone() else {
            self.update_dialog_open = false;
            return;
        };
        let dl = self.update_download.as_ref().and_then(|s| s.lock().ok().map(|g| g.clone()));
        let installing = self.update_installing.is_some();
        let text = self.c("text");
        let sub = self.c("subtext");
        let card = self.c("main-elevated");
        let accent = self.c("button");
        let error_col = self.c("notification-error");
        let update_error = self.update_error.clone();
        let mut close = false;
        let mut start_dl = false;
        let mut skip_ver = false;
        let mut cancel_dl = false;
        let modal = egui::Modal::new(egui::Id::unique("tonebox-update"))
            .frame(Frame::new().fill(card).corner_radius(self.card_radius()).inner_margin(Margin::same(24)))
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.label(egui::RichText::new(&rel.title).font(bold(20.0)).color(text));
                ui.add_space(4.0);
                let meta = if rel.published_at.is_empty() {
                    format!("Installed v{}  ·  newest v{}", updater::CURRENT_VERSION, rel.version)
                } else {
                    format!("Installed v{}  ·  newest v{}  ·  {}", updater::CURRENT_VERSION, rel.version, rel.published_at)
                };
                ui.label(egui::RichText::new(meta).font(regular(13.0)).color(sub));
                ui.add_space(12.0);
                if !rel.changelog.is_empty() {
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(&rel.changelog).font(regular(13.0)).color(text)).wrap());
                    });
                    ui.add_space(12.0);
                } else {
                    ui.add(egui::Label::new(egui::RichText::new("The notes for this release are on the GitHub page.").font(regular(13.0)).color(sub)).wrap());
                    ui.add_space(12.0);
                }
                if installing {
                    ui.label(egui::RichText::new("Updating Tonebox…").font(regular(14.0)).color(text));
                    ui.add_space(8.0);
                    ui.spinner();
                    ui.add_space(8.0);
                    ui.add(egui::Label::new(egui::RichText::new("Tonebox closes and restarts by itself. You don't need to do anything.").font(regular(13.0)).color(sub)).wrap());
                } else if let Some(ref d) = dl {
                    ui.label(egui::RichText::new(&d.phase).font(regular(13.0)).color(text));
                    ui.add_space(6.0);
                    ui.add(egui::ProgressBar::new(d.frac()).show_percentage());
                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if d.running && ui.button("Cancel").clicked() {
                            cancel_dl = true;
                        }
                    });
                } else {
                    ui.add(egui::Label::new(egui::RichText::new("Downloads Tonebox Setup from GitHub, verifies its SHA-256 checksum, and runs the installer.").font(regular(12.0)).color(sub)).wrap());
                    if let Some(err) = update_error {
                        ui.add_space(8.0);
                        ui.add(egui::Label::new(egui::RichText::new(err).font(regular(13.0)).color(error_col)).wrap());
                    }
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        #[cfg(target_os = "windows")]
                        {
                            let can_dl = rel.installer_url.is_some();
                            let main = egui::Button::new(egui::RichText::new("Download & Run Setup").font(bold(14.0)).color(on(accent))).fill(accent).corner_radius(16).min_size(vec2(0.0, 32.0));
                            if ui.add_enabled(can_dl, main).clicked() {
                                start_dl = true;
                            }
                        }
                        if ui.button("Later").clicked() {
                            close = true;
                        }
                        if ui.button("Skip version").clicked() {
                            skip_ver = true;
                        }
                        if ui.button("GitHub").clicked() {
                            updater::open_url(&rel.html_url);
                        }
                    });
                }
            });
        if !installing && modal.should_close() && dl.as_ref().is_none_or(|d| !d.running) {
            close = true;
        }
        if cancel_dl {
            if let Some(slot) = &self.update_download {
                if let Ok(mut g) = slot.lock() {
                    g.cancelled = true;
                }
            }
        }
        if start_dl {
            self.update_setup_launched = false;
            self.update_error = None;
            self.update_download = Some(updater::spawn_download_and_verify(ctx.clone(), rel.clone()));
        }
        if skip_ver {
            self.settings.skipped_version = rel.version;
            self.save_settings();
            self.update_dialog_open = false;
        } else if close {
            self.update_dialog_open = false;
        }
    }

    /// The playlist dialogs (new, rename, delete), drawn over the window.
    pub(super) fn playlist_dialog(&mut self, ctx: &egui::Context) {
        let text = self.c("text");
        let sub = self.c("subtext");
        let card = self.c("main-elevated");
        let accent = self.c("button");
        let danger = self.c("notification-error");

        if let Some((draft, uris)) = self.new_playlist.take() {
            let mut typed = draft;
            let mut save = false;
            let mut cancel = ctx.input(|i| i.key_pressed(Key::Escape));
            let modal = egui::Modal::new(egui::Id::unique("tonebox-new-playlist"))
                .frame(Frame::new().fill(card).corner_radius(self.card_radius()).inner_margin(Margin::same(24)))
                .show(ctx, |ui| {
                    ui.set_width(400.0);
                    ui.label(egui::RichText::new("New playlist").font(bold(20.0)).color(text));
                    ui.add_space(8.0);
                    let line = if uris.is_empty() {
                        "Give the playlist a name.".to_string()
                    } else if uris.len() == 1 {
                        "Name the playlist for this song.".to_string()
                    } else {
                        format!("Name the playlist for these {} songs.", uris.len())
                    };
                    ui.label(egui::RichText::new(line).font(regular(13.0)).color(sub));
                    ui.add_space(12.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut typed).hint_text("Playlist name").font(regular(15.0)).desired_width(ui.available_width()));
                    if !r.has_focus() {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        save = true;
                    }
                    ui.add_space(20.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let main = egui::Button::new(egui::RichText::new("Create").font(bold(14.0)).color(on(accent))).fill(accent).corner_radius(16).min_size(vec2(0.0, 32.0));
                        if ui.add_enabled(new_playlist_name(&typed).is_some(), main).clicked() {
                            save = true;
                        }
                        if ui.add(egui::Button::new(egui::RichText::new("Cancel").font(bold(14.0)).color(text)).frame(false).min_size(vec2(0.0, 32.0))).clicked() {
                            cancel = true;
                        }
                    });
                });
            if save {
                if let Some((op, arg, done)) = new_playlist_edit(&typed, &uris) {
                    self.edit(op, arg, done, &[]);
                } else {
                    self.new_playlist = Some((typed, uris));
                }
            } else if !cancel && !modal.should_close() {
                // Still typing: keep the draft for the next frame.
                self.new_playlist = Some((typed, uris));
            }
        }

        if let Some((uri, draft)) = self.rename_playlist.take() {
            let mut typed = draft;
            let mut save = false;
            let mut cancel = ctx.input(|i| i.key_pressed(Key::Escape));
            let modal = egui::Modal::new(egui::Id::unique("tonebox-rename"))
                .frame(Frame::new().fill(card).corner_radius(self.card_radius()).inner_margin(Margin::same(24)))
                .show(ctx, |ui| {
                    ui.set_width(380.0);
                    ui.label(egui::RichText::new("Rename playlist").font(bold(20.0)).color(text));
                    ui.add_space(12.0);
                    let r = ui.add(egui::TextEdit::singleline(&mut typed).font(regular(15.0)).desired_width(ui.available_width()));
                    if !r.has_focus() {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        save = true;
                    }
                    ui.add_space(20.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let main = egui::Button::new(egui::RichText::new("Save").font(bold(14.0)).color(on(accent))).fill(accent).corner_radius(16).min_size(vec2(0.0, 32.0));
                        if ui.add_enabled(!typed.trim().is_empty(), main).clicked() {
                            save = true;
                        }
                        if ui.add(egui::Button::new(egui::RichText::new("Cancel").font(bold(14.0)).color(text)).frame(false).min_size(vec2(0.0, 32.0))).clicked() {
                            cancel = true;
                        }
                    });
                });
            if save {
                let name = typed.trim().to_string();
                if !name.is_empty() {
                    let done = format!("Renamed to {name}");
                    let reload = uri.clone();
                    self.edit("renamePlaylist", json!({"uri": uri, "name": name}), done, &[reload.as_str()]);
                } else {
                    self.rename_playlist = Some((uri, typed));
                }
            } else if !cancel && !modal.should_close() {
                // Still typing: keep the draft for the next frame.
                self.rename_playlist = Some((uri, typed));
            }
        }

        if let Some((uri, name)) = self.delete_playlist.take() {
            let mut delete = false;
            let mut cancel = ctx.input(|i| i.key_pressed(Key::Escape));
            let modal = egui::Modal::new(egui::Id::unique("tonebox-delete-playlist"))
                .frame(Frame::new().fill(card).corner_radius(self.card_radius()).inner_margin(Margin::same(24)))
                .show(ctx, |ui| {
                    ui.set_width(400.0);
                    ui.label(egui::RichText::new("Delete playlist?").font(bold(20.0)).color(text));
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(format!("\"{name}\" will be removed from your account. This can't be undone.")).font(regular(14.0)).color(sub));
                    ui.add_space(20.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let main = egui::Button::new(egui::RichText::new("Delete").font(bold(14.0)).color(on(danger))).fill(danger).corner_radius(16).min_size(vec2(0.0, 32.0));
                        if ui.add(main).clicked() {
                            delete = true;
                        }
                        if ui.add(egui::Button::new(egui::RichText::new("Cancel").font(bold(14.0)).color(text)).frame(false).min_size(vec2(0.0, 32.0))).clicked() {
                            cancel = true;
                        }
                    });
                });
            if delete {
                let done = format!("Deleted {name}");
                if self.route == Route::Open(uri.clone()) {
                    self.go(Route::Home);
                }
                self.edit("deletePlaylist", json!(uri), done, &[]);
            } else if !cancel && !modal.should_close() {
                self.delete_playlist = Some((uri, name));
            }
        }
    }

}

/// The trimmed name for a new playlist, or None while the name is empty.
fn new_playlist_name(draft: &str) -> Option<String> {
    let name = draft.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The edit command for a named new playlist, with any songs to add after it is made.
fn new_playlist_edit(draft: &str, uris: &[String]) -> Option<(&'static str, serde_json::Value, String)> {
    let name = new_playlist_name(draft)?;
    Some(("newPlaylist", json!({"name": name, "uris": uris}), format!("Created playlist {name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_playlist_needs_a_trimmed_nonempty_name() {
        assert_eq!(new_playlist_name(""), None);
        assert_eq!(new_playlist_name("   "), None);
        assert_eq!(new_playlist_name("  Road trip  "), Some("Road trip".into()));
        assert!(new_playlist_edit("  ", &[]).is_none());
    }

    #[test]
    fn creating_a_playlist_carries_its_name_and_songs() {
        let uris = vec!["spotify:track:a".to_string(), "spotify:track:b".to_string()];
        let (op, arg, done) = new_playlist_edit("  Pressure mix ", &uris).expect("valid name");
        assert_eq!(op, "newPlaylist");
        assert_eq!(arg, json!({"name": "Pressure mix", "uris": ["spotify:track:a", "spotify:track:b"]}));
        assert_eq!(done, "Created playlist Pressure mix");
        let (_, empty, _) = new_playlist_edit("Empty list", &[]).expect("valid name");
        assert_eq!(empty, json!({"name": "Empty list", "uris": []}));
    }
}
