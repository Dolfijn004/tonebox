//! "Make it yours": one panel with everything that changes how Tonebox looks and behaves.
//!
//! It is opened by the sliders button in the top bar, and it floats under the top-right buttons.
//! Every row saves the same setting the rest of the app reads, so the panel and the pages behind it
//! always agree. The theme cards paint their own colours, which means a card looks like the theme it
//! offers, whatever theme is in use. This panel is the one way in to everything that changes Tonebox
//! and Spotify's engine: the buttons that used to sit next to it now have a row of their own here.

use super::*;

/// The top-bar button that opens the panel. A running timer keeps its countdown in the hover.
pub fn toggle_button(app: &mut TonApp, ui: &mut Ui) {
    let on = app.panel_open;
    let now = Instant::now();
    let left = app.timers.sleep_left(now).or_else(|| app.timers.remind_left(now));
    let busy = app.timers.busy();
    let (sub, text, accent) = (app.c("subtext"), app.c("text"), app.c("accent"));
    let tip = match left {
        Some(d) => format!("Make it yours · {}", crate::timers::clock(d)),
        None => "Make it yours".to_string(),
    };
    if icon_button(ui, Icon::Sliders, 32.0, 0.6, if on || busy { accent } else { sub }, text, true).on_hover_text(tip).clicked() {
        app.panel_open = !app.panel_open;
    }
}

/// Draws the panel while it is open.
pub fn draw(app: &mut TonApp, ctx: &egui::Context) {
    if !app.panel_open {
        return;
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.panel_open = false;
        return;
    }
    let text = app.c("text");
    let sub = app.c("subtext");
    let card = app.c("card");
    let border = app.c("border-inactive");
    let max_h = (ctx.content_rect().height() * 0.82).max(320.0);
    egui::Area::new(egui::Id::unique("make-it-yours"))
        .anchor(Align2::RIGHT_TOP, vec2(-14.0, 46.0))
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            Frame::new().fill(card).corner_radius(12).stroke(Stroke::new(1.0, border)).inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.set_width(348.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Make it yours").font(bold(20.0)).color(text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 28.0, 0.5, sub, text, true).on_hover_text("Close").clicked() {
                            app.panel_open = false;
                        }
                    });
                });
                ui.add_space(2.0);
                ui.label(egui::RichText::new("Everything that changes how Tonebox looks and behaves, in one place.").font(regular(12.0)).color(sub));
                ui.add_space(10.0);
                // The list needs a real height, or it stops after a few rows. Keep it inside the window.
                let cap = max_h.min(ctx.content_rect().height() - 80.0).max(220.0);
                // --panel-scroll N starts the list N rows down, so a screenshot can show the bottom.
                let start_row = std::env::args()
                    .position(|a| a == "--panel-scroll")
                    .and_then(|i| std::env::args().nth(i + 1))
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(0.0);
                let mut list = egui::ScrollArea::vertical().id_salt("make-it-yours-scroll").max_height(cap).auto_shrink([false, true]);
                if start_row > 0.0 {
                    list = list.vertical_scroll_offset(start_row * 30.0);
                }
                list.show(ui, |ui| {
                  // Paint the list's own paper, so no white gap shows under the rows.
                  Frame::new().fill(card).show(ui, |ui| {
                    themes(app, ui, ctx, text, sub);
                    app.record_motion_option(ui);
                    if app.mcloud_on() {
                        if ui.checkbox(&mut app.settings.mcloud_full_controls,"Use standard player bar").changed(){app.save_settings();}
                        if ui.checkbox(&mut app.settings.mcloud_still,"Reduce player motion").changed(){app.save_settings();}
                    }
                    heading(ui, "Audio and playback", sub);
                    if pill(ui, "Spotify settings", app.c("button"), on(app.c("button")), None).clicked() {
                        app.panel_open = false;
                        app.go(Route::Settings);
                    }
                    ui.label(egui::RichText::new("Stream and download quality, volume normalisation, crossfade, autoplay and the equaliser.").font(regular(12.0)).color(sub));
                    ui.label(
                        egui::RichText::new("On the free plan Spotify plays its ads in its own engine. Tonebox never skips, mutes or hides that audio.")
                            .font(regular(11.0))
                            .color(with_alpha(sub, 0.85)),
                    );

                    extras(app, ui, text, sub);

                    discord_section(app, ui, text, sub);
                    heading(ui, "Window", sub);
                    let mut save = false;
                    if let Some(v) = toggle_row(ui, "Your Library", "The list of playlists on the left.", app.settings.show_left, text, sub, app.c("accent")) {
                        app.settings.show_left = v;
                        save = true;
                    }
                    if let Some(v) = toggle_row(ui, "Right panel", "Now playing or the queue on the right.", app.settings.show_npv, text, sub, app.c("accent")) {
                        app.settings.show_npv = v;
                        save = true;
                    }
                    if let Some(v) = toggle_row(ui, "Cover glow", "A soft light in the colour of the cover, behind the panels.", app.settings.cover_glow, text, sub, app.c("accent")) {
                        app.settings.cover_glow = v;
                        save = true;
                    }
                    if save {
                        app.save_settings();
                    }

                    heading(ui, "Spotify's engine", sub);
                    let mut save = false;
                    if let Some(v) = toggle_row(ui, "Start Spotify with Tonebox", "The engine is ready when the window opens.", app.settings.auto_start, text, sub, app.c("accent")) {
                        app.settings.auto_start = v;
                        save = true;
                    }
                    if let Some(v) = toggle_row(ui, "Keep Spotify's window hidden", "Only Tonebox is on screen, not Spotify's own window.", app.settings.hide_engine, text, sub, app.c("accent")) {
                        app.settings.hide_engine = v;
                        save = true;
                    }
                    if let Some(v) = toggle_row(ui, "Close Spotify when Tonebox closes", "Only when Tonebox started it.", app.settings.quit_engine, text, sub, app.c("accent")) {
                        app.settings.quit_engine = v;
                        save = true;
                    }
                    if let Some(v) = toggle_row(ui, "Lean engine", "Lighter launch switches, an undrawn page and memory freed when idle.", app.settings.lean_engine, text, sub, app.c("accent")) {
                        app.settings.lean_engine = v;
                        save = true;
                    }
                    if save {
                        app.save_settings();
                    }
                    // The way to Spotify's own window, for the things only it can do: the Marketplace
                    // and its settings. It used to sit behind the Spicetify button.
                    ui.horizontal_wrapped(|ui| {
                        if pill(ui, "Show Spotify's window", Color32::TRANSPARENT, text, Some(sub))
                            .on_hover_text("For the Marketplace and the settings that only exist inside Spotify.")
                            .clicked()
                        {
                            app.panel_open = false;
                            app.show_engine();
                        }
                        if pill(ui, "Hide it again", Color32::TRANSPARENT, text, Some(sub)).clicked() {
                            app.hide_engine();
                        }
                    });
                    let apps = app.info.as_ref().map(|i| i.apps.clone()).unwrap_or_else(|| app.setup.custom_apps.clone());
                    let what = if apps.is_empty() {
                        "Custom apps: none installed.".to_string()
                    } else {
                        format!("Custom apps: {}.", apps.join(", "))
                    };
                    ui.label(egui::RichText::new(what).font(regular(11.0)).color(with_alpha(sub, 0.85)));

                    heading(ui, "Extensions", sub);
                    if pill(ui, "Open extensions", app.c("button"), on(app.c("button")), None)
                        .on_hover_text("Spicetify extensions: which ones are really there, what each one does, where its controls are, and install or remove.")
                        .clicked()
                    {
                        app.panel_open = false;
                        app.go(Route::Extensions);
                    }
                    ui.label(
                        egui::RichText::new("They run inside Spotify's engine. A row says installed only when its file is really there.")
                            .font(regular(12.0))
                            .color(sub),
                    );

                    heading(ui, "Your own style", sub);
                    let mut save = false;
                    if let Some(v) = toggle_row(ui, "Use my CSS", "custom.css, from the Customize page or the settings folder.", app.settings.custom_css, text, sub, app.c("accent")) {
                        app.settings.custom_css = v;
                        save = true;
                    }
                    if let Some(v) = toggle_row(ui, "Run my script", "custom.js, in Spotify's engine. It has access to the Spotify account.", app.settings.custom_js, text, sub, app.c("accent")) {
                        app.settings.custom_js = v;
                        save = true;
                        // The switch starts or stops the script now, so the buttons it adds appear
                        // or go at once instead of after a restart.
                        if v {
                            app.start_script();
                        } else {
                            app.stop_script();
                        }
                    }
                    if save {
                        app.save_settings();
                        let ctx = ui.ctx().clone();
                        app.apply_theme(&ctx);
                    }
                    if pill(ui, "Edit CSS and JavaScript", Color32::TRANSPARENT, text, Some(sub)).clicked() {
                        app.panel_open = false;
                        app.go(Route::Customize);
                    }

                    heading(ui, "Updates", sub);
                    if let Some(v) = toggle_row(ui, "Check on startup", "Tonebox asks GitHub for a newer release.", app.settings.auto_check_updates, text, sub, app.c("accent")) {
                        app.settings.auto_check_updates = v;
                        app.save_settings();
                    }
                    ui.horizontal_wrapped(|ui| {
                        let busy = app.update_check.is_some();
                        if pill(ui, if busy { "Checking…" } else { "Check now" }, Color32::TRANSPARENT, if busy { sub } else { text }, Some(sub)).clicked() && !busy {
                            app.update_status = "Checking GitHub for updates…".into();
                            app.update_check = Some(updater::spawn_check(ui.ctx().clone(), true));
                        }
                        ui.label(egui::RichText::new(&app.update_status).font(regular(12.0)).color(sub));
                    });

                    heading(ui, "Keyboard", sub);
                    shortcuts(ui, text, sub, app.c("main-elevated"));

                    ui.add_space(14.0);
                    ui.label(egui::RichText::new(format!("Tonebox {}", updater::CURRENT_VERSION)).font(regular(11.0)).color(with_alpha(sub, 0.8)));
                  });
                });
            });
        });
}

fn heading(ui: &mut Ui, title: &str, sub: Color32) {
    ui.add_space(16.0);
    ui.label(egui::RichText::new(title).font(bold(13.0)).color(sub));
    ui.add_space(4.0);
}

/// The extra tools that used to sit behind the Extras menu in the top bar.
fn extras(app: &mut TonApp, ui: &mut Ui, text: Color32, sub: Color32) {
    heading(ui, "Extras", sub);
    let now = Instant::now();
    let accent = app.c("accent");
    if let Some(left) = app.timers.sleep_left(now) {
        ui.label(egui::RichText::new(format!("Sleep timer in {}", crate::timers::clock(left))).font(regular(12.0)).color(accent));
    }
    if let Some(left) = app.timers.remind_left(now) {
        ui.label(egui::RichText::new(format!("Reminder in {}", crate::timers::clock(left))).font(regular(12.0)).color(accent));
    }

    ui.label(egui::RichText::new("Sleep timer").font(regular(14.0)).color(text));
    ui.horizontal_wrapped(|ui| {
        for (mins, label) in [(15u64, "15 minutes"), (30, "30 minutes"), (45, "45 minutes"), (60, "1 hour")] {
            if pill(ui, label, Color32::TRANSPARENT, text, Some(sub)).clicked() {
                app.timers.sleep_in(now, Duration::from_secs(mins * 60), label);
                crate::logger::info(&format!("sleep timer: {label}"));
                app.notify(format!("Pausing in {label}"));
            }
        }
        if pill(ui, "End of song", Color32::TRANSPARENT, text, Some(sub)).clicked() {
            let (pos, dur) = (app.progress_ms(), app.state.dur);
            app.timers.sleep_at_song_end(now, pos, dur);
            crate::logger::info("sleep timer: the end of this song");
            app.notify("Pausing when this song ends");
        }
        if pill(ui, "Off", Color32::TRANSPARENT, text, Some(sub)).clicked() {
            let had = app.timers.cancel_sleep();
            crate::logger::info("sleep timer: off");
            app.notify(if had { "Sleep timer off" } else { "No sleep timer was set" });
        }
    });
    ui.add_space(8.0);

    let (uri, name, ad) = (app.state.uri.clone(), app.state.name.clone(), app.state.ad);
    ui.label(egui::RichText::new("Remind me of this song").font(regular(14.0)).color(text));
    if uri.is_empty() || ad {
        ui.label(egui::RichText::new("Play a song first.").font(regular(11.0)).color(sub));
    } else {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        text_clip(ui.painter(), r.left_top(), Align2::LEFT_TOP, &name, regular(11.0), sub, r.width());
        ui.horizontal_wrapped(|ui| {
            for (mins, label) in [(5u64, "in 5 minutes"), (15, "in 15 minutes"), (30, "in 30 minutes"), (60, "in 1 hour")] {
                if pill(ui, label, Color32::TRANSPARENT, text, Some(sub)).clicked() {
                    app.timers.remind_in(now, Duration::from_secs(mins * 60), &uri, &name);
                    crate::logger::info(&format!("reminder: {name} {label}"));
                    app.notify(format!("Will play {name} {label}"));
                }
            }
            if pill(ui, "Cancel the reminder", Color32::TRANSPARENT, text, Some(sub)).clicked() {
                let had = app.timers.cancel_remind();
                crate::logger::info("reminder: cancelled");
                app.notify(if had { "Reminder cancelled" } else { "No reminder was set" });
            }
        });
    }
    ui.add_space(8.0);

    let here = app.progress_ms();
    ui.label(egui::RichText::new(format!("Loop · {}", app.ab.label())).font(regular(14.0)).color(text));
    ui.horizontal_wrapped(|ui| {
        if pill(ui, &format!("Mark A at {}", fmt_ms(here)), Color32::TRANSPARENT, text, Some(sub)).clicked() {
            app.loop_song = app.state.uri.clone();
            let msg = app.ab.set_a(here);
            crate::logger::info(&format!("loop: {msg}"));
            app.notify(msg);
        }
        if pill(ui, &format!("Mark B at {}", fmt_ms(here)), Color32::TRANSPARENT, text, Some(sub)).clicked() {
            match app.ab.set_b(here) {
                Ok(msg) => {
                    crate::logger::info(&format!("loop: {msg}"));
                    app.notify(msg);
                }
                Err(e) => app.notify(e),
            }
        }
        if pill(ui, "Clear the loop", Color32::TRANSPARENT, text, Some(sub)).clicked() {
            let had = app.ab.clear();
            crate::logger::info("loop: cleared");
            app.notify(if had { "Loop cleared" } else { "No loop was set" });
        }
    });
    ui.add_space(8.0);

    ui.horizontal_wrapped(|ui| {
        if pill(ui, if app.mini.open { "Close the mini player" } else { "Mini player" }, Color32::TRANSPARENT, text, Some(sub)).clicked() {
            let on = !app.mini.open;
            app.set_mini_player(on);
        }
        if pill(ui, "Your listening", Color32::TRANSPARENT, text, Some(sub)).clicked() {
            app.panel_open = false;
            app.go(Route::Stats);
        }
    });
}

/// One setting: a name, a line that says what it does, and a switch on the right.
fn toggle_row(ui: &mut Ui, title: &str, body: &str, value: bool, text: Color32, sub: Color32, accent: Color32) -> Option<bool> {
    let mut next = None;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(title).font(regular(14.0)).color(text));
            ui.label(egui::RichText::new(body).font(regular(11.0)).color(sub));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            next = super::switch(ui, value, true, accent, sub, "Off", "On");
        });
    });
    next
}

/// The built-in themes and reviewed marketplace ports, two to a row, with the one in use ringed.
fn themes(app: &mut TonApp, ui: &mut Ui, ctx: &egui::Context, text: Color32, sub: Color32) {
    heading(ui, "Theme", sub);
    let current = app.settings.builtin.clone();
    let accent = app.c("accent");
    let list = crate::themes::all();
    for pair in list.chunks(2) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for t in pair {
                let (r, resp) = ui.allocate_exact_size(vec2(170.0, 62.0), Sense::click());
                let p = ui.painter();
                // The card shows the theme's shape too: its corners, its gap and its row height.
                let sh = crate::themes::shape(t.name);
                let outer = ((sh.radius as f32) / 2.0).clamp(1.0, 10.0) as u8;
                p.rect_filled(r, outer, t.color("main"));
                p.rect_filled(Rect::from_min_max(r.left_top(), pos2(r.left() + 5.0, r.bottom())), outer, t.color("sidebar"));
                for (i, k) in ["card", "accent", "button", "text"].iter().enumerate() {
                    p.circle_filled(pos2(r.left() + 20.0 + i as f32 * 13.0, r.top() + 15.0), 5.0, t.color(k));
                }
                let small = ((sh.radius as f32) / 2.5).clamp(1.0, 8.0) as u8;
                let boxr = Rect::from_min_size(pos2(r.right() - 54.0, r.top() + 9.0), vec2(44.0, 45.0));
                p.rect_filled(boxr, small, with_alpha(t.color("card"), 0.95));
                let g = (sh.gap / 4.0).clamp(1.0, 4.0);
                let rh = (sh.row / 9.0).clamp(3.0, 8.0);
                let mut y = boxr.top() + 4.0 + g;
                for i in 0..3 {
                    let lr = Rect::from_min_size(pos2(boxr.left() + 4.0 + g, y), vec2(boxr.width() - 8.0 - g, rh));
                    p.rect_filled(lr, (small / 2).max(1), with_alpha(if i == 0 { t.color("accent") } else { t.color("subtext") }, if i == 0 { 0.9 } else { 0.45 }));
                    y += rh + g * 0.8;
                }
                let active = current == t.name;
                p.rect_stroke(r, outer, Stroke::new(if active { 2.0 } else { 1.0 }, if active { accent } else if resp.hovered() { text } else { with_alpha(sub, 0.4) }), StrokeKind::Inside);
                text_clip(p, pos2(r.left() + 10.0, r.top() + 36.0), Align2::LEFT_CENTER, t.name, bold(13.0), t.color("text"), r.width() - 20.0);
                text_clip(p, pos2(r.left() + 10.0, r.top() + 51.0), Align2::LEFT_CENTER, t.origin, regular(10.0), t.color("subtext"), r.width() - 20.0);
                if resp.on_hover_text(format!("Use {}\n{}", t.name, t.origin)).clicked() {
                    app.settings.builtin = t.name.to_string();
                    app.settings.follow_spicetify = false;
                    app.save_settings();
                    app.apply_theme(ctx);
                }
            }
        });
        ui.add_space(6.0);
    }
    ui.horizontal_wrapped(|ui| {
        if app.settings.builtin.is_empty() && app.settings.follow_spicetify {
            ui.label(egui::RichText::new("Following Spotify's theme.").font(regular(12.0)).color(sub));
        } else if pill(ui, "Follow Spotify's theme", Color32::TRANSPARENT, text, Some(sub)).clicked() {
            app.settings.builtin = String::new();
            app.settings.follow_spicetify = true;
            app.save_settings();
            app.apply_theme(ctx);
        }
        // The Spicetify theme and scheme picker, and the page that installs and removes extensions.
        if pill(ui, "Browse Marketplace themes", Color32::TRANSPARENT, accent, None)
            .on_hover_text("Every Spicetify theme with its schemes, and the Extensions page")
            .clicked()
        {
            app.panel_open = false;
            app.go(Route::Spicetify);
        }
    });
}

/// The shortcuts Tonebox really listens for (see the key handling in app.rs).
fn shortcuts(ui: &mut Ui, text: Color32, sub: Color32, el: Color32) {
    const KEYS: &[(&str, &str)] = &[
        ("Space", "Play or pause"),
        ("Ctrl + Right", "Next song"),
        ("Ctrl + Left", "Previous song"),
        ("Ctrl + Up", "Volume up"),
        ("Ctrl + Down", "Volume down"),
        ("Shift + Right", "Forward 5 seconds"),
        ("Shift + Left", "Back 5 seconds"),
        ("Ctrl + S", "Shuffle"),
        ("Ctrl + R", "Repeat"),
        ("Ctrl + K", "Search"),
        ("Ctrl + N", "New playlist"),
        ("Alt + Left", "Back"),
        ("Alt + Right", "Forward"),
        ("Alt + A", "Set loop start (A)"),
        ("Alt + B", "Set loop end (B)"),
        ("Alt + X", "Clear the loop"),
        ("Alt + Shift + B", "Like the playing song"),
        ("Alt + Shift + H", "Home"),
        ("Alt + Shift + S", "Liked Songs"),
        ("Alt + Shift + Q", "Queue"),
        ("Alt + Shift + R", "Show or hide the right panel"),
        ("Alt + Shift + L", "Show or hide Your Library"),
        ("Enter", "Play the selected song"),
        ("Delete", "Remove the selected song"),
        ("Ctrl + C", "Copy the selected song's link"),
    ];
    for (key, what) in KEYS {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let _ = chip(ui, key, false, el, el, text);
            ui.label(egui::RichText::new(*what).font(regular(12.0)).color(sub));
        });
    }
}

#[cfg(test)]
#[test]
fn rich_presence_settings_render_off_by_default_and_show_privacy_options_only_after_opt_in() {
    fn texts(s: &egui::Shape, out: &mut Vec<String>) {
        match s {egui::Shape::Text(t) => out.push(t.galley.text().into()),egui::Shape::Vec(v)=>for sh in v {texts(sh,out)},_=>{}}
    }
    let ctx=egui::Context::default();
    let mut app=TonApp::test_app(&ctx);
    assert!(!app.settings.discord.enabled);
    for on in [false,true] {
        app.settings.discord.enabled=on;
        let result=ctx.run_ui(egui::RawInput::default(),|ui|discord_section(&mut app,ui,Color32::WHITE,Color32::GRAY));
        let mut labels=Vec::new();for sh in result.shapes {texts(&sh.shape,&mut labels);}
        assert!(labels.iter().any(|s|s=="Share on Discord"),"{labels:?}");
        assert_eq!(labels.iter().any(|s|s=="Use my Spotify portrait"),on);
        assert_eq!(labels.iter().any(|s|s.contains("not a synced session")),on);
    }
}
fn discord_section(app: &mut TonApp, ui: &mut Ui, text: Color32, sub: Color32) {
    heading(ui, "Discord · Now playing", sub);
    let mut changed=false;
    if let Some(v)=toggle_row(ui,"Share on Discord","Share the current title, artists, album, cover and playback time with people who can see your Discord activity. Off by default.",app.settings.discord.enabled,text,sub,app.c("accent")) {
        app.settings.discord.enabled=v; changed=true;
    }
    if app.settings.discord.enabled {
        if let Some(v)=toggle_row(ui,"Use my Spotify portrait","Use your public profile photo instead of the album cover.",app.settings.discord.avatar,text,sub,app.c("accent")) {
            app.settings.discord.avatar=v; changed=true;
        }
        let id_missing=app.settings.discord.id().is_none();
        egui::CollapsingHeader::new("Discord application ID").default_open(id_missing).show(ui,|ui|{
            let edit=ui.add(egui::TextEdit::singleline(&mut app.settings.discord.application_id).char_limit(20).hint_text("Public application ID"));
            if edit.changed() { changed=true; }
        });
        let line=if id_missing {"Enter the public ToneBox application ID, not a token."}
            else if app.presence.status().is_empty() {"Ready. Play a public track in Spotify with Discord desktop open."}
            else {app.presence.status()};
        ui.label(egui::RichText::new(line).font(regular(12.0)).color(sub));
        ui.label(egui::RichText::new("Paused, private and local tracks stay off your card. Friends can play the track in ToneBox or Spotify. This is not a synced session.").font(regular(11.0)).color(sub));
    }
    if changed {app.set_presence_options();app.save_settings();}
}
