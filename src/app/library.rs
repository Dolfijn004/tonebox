use super::*;

impl TonApp {
    // ------------------------------------------------------------- library panel
    pub(super) fn library_panel(&mut self, ui: &mut Ui) {
        let text = self.c("text");
        let sub = self.c("subtext");
        let card = self.c("main-elevated");
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            let (r, resp) = ui.allocate_exact_size(vec2(180.0, 32.0), Sense::click());
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "Your Library", bold(16.0), if resp.hovered() { text } else { mix(text, sub, 0.15) });
            if resp.on_hover_text("Collapse Your Library").clicked() {
                self.settings.show_left = false;
                self.save_settings();
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(16.0);
            ui.spacing_mut().item_spacing.x = 8.0;
            for (label, kind) in [("Playlists", "playlist"), ("Albums", "album"), ("Artists", "artist"), ("Podcasts", "show")] {
                if !self.library.iter().any(|c| c.kind == kind) && kind == "show" {
                    continue;
                }
                let sel = self.lib_filter == Some(kind);
                if chip(ui, label, sel, card, text, text).clicked() {
                    self.lib_filter = if sel { None } else { Some(kind) };
                }
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if self.lib_search_open {
                let r = ui.add(egui::TextEdit::singleline(&mut self.lib_query).hint_text("Search in Your Library").desired_width(ui.available_width() - 110.0));
                if r.lost_focus() && self.lib_query.is_empty() {
                    self.lib_search_open = false;
                }
            } else if icon_button(ui, Icon::Search, 32.0, 0.5, sub, text, true).on_hover_text("Search in Your Library").clicked() {
                self.lib_search_open = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(16.0);
                ui.label(egui::RichText::new("Recents").color(sub).font(regular(14.0)));
            });
        });
        ui.add_space(4.0);

        let q = self.lib_query.to_lowercase();
        let mut rows: Vec<Card> = Vec::new();
        if self.lib_filter.is_none() || self.lib_filter == Some("playlist") {
            rows.push(Card { kind: "collection".into(), uri: LIKED.into(), name: "Liked Songs".into(), sub: "Playlist".into(), img: String::new(), pinned: true, edit: true, own: true });
        }
        rows.extend(self.library.iter().filter(|c| self.lib_filter.is_none_or(|f| c.kind == f)).cloned());
        rows.retain(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || c.sub.to_lowercase().contains(&q));

        egui::ScrollArea::vertical().id_salt("library").auto_shrink([false, false]).show(ui, |ui| {
            if !self.library_loaded && self.conn == Conn::Connected {
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.spinner();
                });
            }
            // Only covers near the viewport are loaded: the sidebar used to request every library
            // cover at once, including rows far below the fold.
            let near = ui.clip_rect().expand2(vec2(0.0, 64.0 * 2.0));
            for c in rows {
                let w = ui.available_width();
                let (rect, resp) = ui.allocate_exact_size(vec2(w, 64.0), Sense::click());
                let row = rect.shrink2(vec2(8.0, 0.0));
                let p = ui.painter().clone();
                let open = self.route == Route::Open(c.uri.clone());
                // A song dragged over a playlist you can add to lights it up; letting go adds it.
                let drop_target = c.edit && egui::DragAndDrop::has_payload_of_type::<DragSongs>(ui.ctx());
                let drop_hover = drop_target && resp.dnd_hover_payload::<DragSongs>().is_some();
                if drop_hover {
                    p.rect_filled(row, 6.0, self.c("highlight-elevated"));
                    p.rect_stroke(row, 6.0, Stroke::new(2.0, self.c("accent")), egui::StrokeKind::Inside);
                } else if open {
                    p.rect_filled(row, 6.0, self.c("highlight-elevated"));
                } else if resp.hovered() && !drop_target {
                    p.rect_filled(row, 6.0, self.c("highlight"));
                }
                if c.edit {
                    if let Some(d) = resp.dnd_release_payload::<DragSongs>() {
                        if c.uri == LIKED {
                            for u in &d.uris {
                                self.edit("libAdd", json!(u), "Added to Liked Songs", &[LIKED]);
                            }
                        } else {
                            self.add_to_playlist(&c, d.uris.clone());
                        }
                    }
                }
                let img = Rect::from_min_size(row.min + vec2(8.0, 8.0), Vec2::splat(48.0));
                if c.kind == "collection" {
                    liked_cover(&p, img, self.c("accent"), self.c("button-active"));
                } else if near.intersects(rect) {
                    self.cov(&p, img, &c.img, 4.0, c.kind == "artist");
                }
                let playing_here = !self.state.ctx.is_empty() && self.state.ctx == c.uri;
                let tx = img.right() + 12.0;
                let maxw = row.right() - tx - 30.0;
                text_clip(&p, pos2(tx, img.top() + 3.0), Align2::LEFT_TOP, &c.name, regular(16.0), if playing_here { self.c("accent") } else { text }, maxw);
                let mut sx = tx;
                if c.pinned {
                    icons::paint(&p, Rect::from_min_size(pos2(sx, img.top() + 29.0), Vec2::splat(13.0)), Icon::Pin, self.c("accent"));
                    sx += 17.0;
                }
                text_clip(&p, pos2(sx, img.top() + 27.0), Align2::LEFT_TOP, &c.sub, regular(14.0), sub, maxw - (sx - tx));
                if playing_here && self.state.playing {
                    icons::paint(&p, Rect::from_center_size(pos2(row.right() - 18.0, row.center().y), Vec2::splat(14.0)), Icon::Bars, self.c("accent"));
                }
                if resp.double_clicked() {
                    self.play(&c.uri, None);
                } else if resp.clicked() {
                    self.go(Route::Open(c.uri.clone()));
                }
                let uri = c.uri.clone();
                resp.context_menu(|ui| {
                    if ui.button("Play").clicked() {
                        self.play(&uri, None);
                        ui.close();
                    }
                    if ui.button("Open").clicked() {
                        self.go(Route::Open(uri.clone()));
                        ui.close();
                    }
                    if c.kind != "collection" {
                        ui.separator();
                        let kind = match c.kind.as_str() { "album" => "album", "artist" => "artist", "show" => "show", _ => "playlist" };
                        let link = format!("https://open.spotify.com/{kind}/{}", uri.rsplit(':').next().unwrap_or(""));
                        if ui.button("Copy link").clicked() {
                            ui.ctx().copy_text(link);
                            ui.close();
                        }
                        // Your own playlists can be renamed or deleted here, with a confirmation
                        // before anything leaves the account.
                        if c.kind == "playlist" && c.own {
                            ui.separator();
                            if ui.button("Rename").clicked() {
                                self.rename_playlist = Some((uri.clone(), c.name.clone()));
                                ui.close();
                            }
                            if ui.button("Delete").clicked() {
                                self.delete_playlist = Some((uri.clone(), c.name.clone()));
                                ui.close();
                            }
                        }
                        // Followed ones can be removed like in Spotify.
                        if !c.own {
                            let label = if c.kind == "artist" { "Unfollow" } else { "Remove from Your Library" };
                            if ui.button(label).clicked() {
                                self.edit("libRemove", json!(uri), format!("Removed {} from Your Library", c.name), &[]);
                                ui.close();
                            }
                        }
                    }
                });
            }
            ui.add_space(12.0);
        });
    }

}
