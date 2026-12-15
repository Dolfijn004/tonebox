use super::*;

impl TonApp {
    pub(super) fn header_gradient(&self, ui: &Ui, base: Color32, height: f32) {
        let rect = ui.max_rect();
        let top = Rect::from_min_size(rect.min, vec2(rect.width(), height));
        let main = with_alpha(self.c("main"), 0.0);
        let mut mesh = egui::Mesh::default();
        let c0 = mix(base, Color32::BLACK, 0.25);
        let c1 = main;
        mesh.colored_vertex(top.left_top(), with_alpha(c0, 0.85));
        mesh.colored_vertex(top.right_top(), with_alpha(c0, 0.85));
        mesh.colored_vertex(top.left_bottom(), c1);
        mesh.colored_vertex(top.right_bottom(), c1);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 2, 3);
        ui.painter().with_clip_rect(rect).add(egui::Shape::mesh(mesh));
    }

    pub(super) fn home(&mut self, ui: &mut Ui) {
        let text = self.c("text");
        let _sub = self.c("subtext");
        let glow = self.glow_color().unwrap_or(self.c("accent"));
        self.header_gradient(ui, mix(glow, self.c("main"), 0.55), 320.0);
        egui::ScrollArea::vertical().id_salt("home").auto_shrink([false, false]).show(ui, |ui| {
            let pad = content_pad(ui.available_width());
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.spacing_mut().item_spacing.x = 8.0;
                for (i, l) in ["All", "Music", "Podcasts"].iter().enumerate() {
                    chip(ui, l, i == 0, with_alpha(self.c("main-elevated"), 0.8), text, text);
                }
            });
            ui.add_space(16.0);
            // Shortcut grid (eight items, like the original's two rows of four).
            let mut quick: Vec<Card> = vec![Card { kind: "collection".into(), uri: "spotify:collection:tracks".into(), name: "Liked Songs".into(), sub: String::new(), img: String::new(), pinned: true, edit: true, own: true }];
            quick.extend(self.library.iter().filter(|c| c.kind != "folder").take(7).cloned());
            let avail = ui.available_width() - pad * 2.0;
            let cols = if avail > 900.0 { 4 } else { 2 };
            let gap = 8.0;
            let tile_w = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
            for chunk in quick.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.spacing_mut().item_spacing.x = gap;
                    for c in chunk {
                        let (rect, resp) = ui.allocate_exact_size(vec2(tile_w, 64.0), Sense::click());
                        let p = ui.painter().clone();
                        let base = with_alpha(mix(self.c("main-elevated"), text, if resp.hovered() { 0.1 } else { 0.0 }), 0.85);
                        p.rect_filled(rect, 4.0, base);
                        let img = Rect::from_min_size(rect.min, Vec2::splat(64.0));
                        if c.kind == "collection" {
                            liked_cover(&p, img, self.c("accent"), self.c("button-active"));
                        } else {
                            self.cov(&p, img, &c.img, 4.0, false);
                        }
                        let here = self.state.ctx == c.uri;
                        text_clip(&p, pos2(img.right() + 12.0, rect.center().y), Align2::LEFT_CENTER, &c.name, bold(14.0), text, tile_w - 64.0 - 70.0);
                        let pc = pos2(rect.right() - 30.0, rect.center().y);
                        let over = ui.interact(Rect::from_center_size(pc, Vec2::splat(36.0)), ui.scope_id().with(("qp", &c.uri)), Sense::click());
                        if resp.hovered() || over.hovered() || here {
                            play_circle(&p, pc, 32.0, self.c("button"), here && self.state.playing, over.hovered());
                        }
                        if over.clicked() {
                            if here { self.control("toggle", json!(null)) } else { self.play(&c.uri, None) }
                        } else if resp.clicked() {
                            self.go(Route::Open(c.uri.clone()));
                        }
                    }
                });
                ui.add_space(gap);
            }
            ui.add_space(24.0);
            let made: Vec<Card> = self.library.iter().filter(|c| c.sub.contains("Spotify") || c.sub.to_lowercase().contains("made for")).cloned().collect();
            let mine: Vec<Card> = self.library.iter().filter(|c| c.kind == "playlist" && !made.iter().any(|m| m.uri == c.uri)).cloned().collect();
            let albums: Vec<Card> = self.library.iter().filter(|c| c.kind == "album").cloned().collect();
            let artists: Vec<Card> = self.library.iter().filter(|c| c.kind == "artist").cloned().collect();
            let name = self.info.as_ref().map(|i| i.user.clone()).unwrap_or_default();
            if !made.is_empty() {
                self.shelf(ui, pad, "Made for", &name, &made);
            }
            self.shelf(ui, pad, "", "Your playlists", &mine);
            self.shelf(ui, pad, "", "Albums you saved", &albums);
            self.shelf(ui, pad, "", "Artists you follow", &artists);
            ui.add_space(32.0);
        });
    }

    pub(super) fn shelf(&mut self, ui: &mut Ui, pad: f32, kicker: &str, title: &str, items: &[Card]) {
        if items.is_empty() {
            return;
        }
        let text = self.c("text");
        let sub = self.c("subtext");
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
                if !kicker.is_empty() {
                    ui.label(egui::RichText::new(kicker).font(regular(13.0)).color(sub));
                }
                ui.label(egui::RichText::new(title).font(bold(24.0)).color(text));
            });
        });
        ui.add_space(8.0);
        let avail = ui.available_width() - pad * 2.0 + 24.0;
        let card_w = 188.0;
        let n = ((avail / card_w).floor() as usize).max(2);
        let w = avail / n as f32;
        ui.horizontal(|ui| {
            ui.add_space(pad - 12.0);
            ui.spacing_mut().item_spacing.x = 0.0;
            for c in items.iter().take(n) {
                self.card(ui, c, w);
            }
        });
        ui.add_space(24.0);
    }

    pub(super) fn card(&mut self, ui: &mut Ui, c: &Card, w: f32) {
        let text = self.c("text");
        let sub = self.c("subtext");
        let (rect, resp) = ui.allocate_exact_size(vec2(w, w + 64.0), Sense::click());
        let p = ui.painter().clone();
        if resp.hovered() {
            p.rect_filled(rect, 6.0, with_alpha(self.c("highlight-elevated"), 0.9));
        }
        let img = Rect::from_min_size(rect.min + vec2(12.0, 12.0), Vec2::splat(w - 24.0));
        self.cov(&p, img, &c.img, 6.0, c.kind == "artist");
        let here = self.state.ctx == c.uri;
        let pc = img.right_bottom() - vec2(30.0, 30.0);
        let over = ui.interact(Rect::from_center_size(pc, Vec2::splat(48.0)), ui.scope_id().with(("cp", &c.uri)), Sense::click());
        if resp.hovered() || over.hovered() || here {
            play_circle(&p, pc, 48.0, self.c("button"), here && self.state.playing, over.hovered());
        }
        let r = text_wrap(&p, pos2(img.left(), img.bottom() + 8.0), &c.name, regular(15.0), text, img.width(), 1);
        text_wrap(&p, pos2(img.left(), r.bottom() + 2.0), &c.sub, regular(13.0), sub, img.width(), 2);
        if over.clicked() {
            if here { self.control("toggle", json!(null)) } else { self.play(&c.uri, None) }
        } else if resp.clicked() {
            self.go(Route::Open(c.uri.clone()));
        }
    }

}
