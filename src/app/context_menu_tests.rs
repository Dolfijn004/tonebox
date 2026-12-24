use super::*;
use eframe::egui::{Event, Key, Modifiers, OutputCommand, PointerButton};
use std::collections::HashMap;

const URI: &str = "spotify:playlist:aaaaaaaaaaaaaaaaaaaaab";
const URL: &str = "https://open.spotify.com/playlist/aaaaaaaaaaaaaaaaaaaaab";
fn boxes(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
    fn visit(s: &egui::Shape, v: &mut Vec<(String, Rect)>) {
        match s {
            egui::Shape::Text(t) => v.push((t.galley.text().into(), t.visual_bounding_rect())),
            egui::Shape::Vec(children) => {
                for s in children {
                    visit(s, v);
                }
            }
            _ => {}
        }
    }
    let mut v = vec![];
    for s in shapes {
        visit(&s.shape, &mut v);
    }
    v
}
fn mouse(p: egui::Pos2, button: PointerButton, pressed: bool) -> Event {
    Event::PointerButton {
        pos: p,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
fn release(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: false,
        repeat: false,
        modifiers,
    }
}
fn key(key: Key, modifiers: Modifiers, repeat: bool) -> Event {
    Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat,
        modifiers,
    }
}
#[test]
fn popup_affordances_mouse_keyboard_guarded_fixture_and_capture() {
    // All output commands stay in egui's memory. Nothing is dispatched to the OS, bridge or player.
    for (width, light, method) in [
        (640, false, "mouse"),
        (320, true, "keyboard"),
        (360, false, "blank-account"),
    ] {
        let ctx = egui::Context::default();
        let mut app = TonApp::test_app(&ctx);
        if method != "blank-account" {
            app.mixes.identify("fixture");
        }
        ctx.set_visuals(if light {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        });
        let c = Card {
            kind: "playlist".into(),
            name: "Discover Weekly".into(),
            sub: "Playlist".into(),
            uri: URI.into(),
            ..Default::default()
        };
        app.library = vec![c.clone()];
        let mut n = 0;
        let h = 420;
        let mut textures: HashMap<egui::TextureId, egui::ColorImage> = HashMap::new();
        let mut frame = |events: Vec<Event>, snap: bool| {
            n += 1;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(width as f32, h as f32),
                    )),
                    events,
                    time: Some(n as f64 / 12.),
                    ..Default::default()
                },
                |ui| {
                    ui.add_space(12.);
                    ui.heading("Your Library");
                    ui.add_space(8.);
                    ui.button(c.name.as_str())
                        .context_menu(|ui| app.sidebar_context_menu(ui, &c));
                },
            );
            for (id, ds) in std::mem::take(&mut out.textures_delta.set) {
                for d in ds {
                    let egui::ImageData::Color(im) = d.image;
                    if let Some([x, y]) = d.pos {
                        let t = textures.get_mut(&id).unwrap();
                        for j in 0..im.height() {
                            for k in 0..im.width() {
                                t[(x + k, y + j)] = im[(k, j)];
                            }
                        }
                    } else {
                        textures.insert(id, (*im).clone());
                    }
                }
            }
            if snap && let Some(dir) = std::env::var_os("TONEBOX_MENUS_PREVIEW_DIR") {
                let mesh = ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
                super::marketplace_capture::raster(width, h, &textures, mesh)
                    .save(PathBuf::from(dir).join(format!("{method}.png")))
                    .unwrap();
            }
            out
        };
        let _ = frame(vec![], false);
        let title = boxes(&frame(vec![], false).shapes)
            .into_iter()
            .find(|(t, _)| t == "Discover Weekly")
            .unwrap()
            .1
            .center();
        let quiet = frame(
            vec![
                key(Key::O, Modifiers::ALT, false),
                release(Key::O, Modifiers::ALT),
            ],
            false,
        );
        assert!(quiet.platform_output.commands.is_empty());
        frame(
            vec![
                Event::PointerMoved(title),
                mouse(title, PointerButton::Secondary, true),
            ],
            false,
        );
        frame(vec![mouse(title, PointerButton::Secondary, false)], false);
        for _ in 0..4 {
            frame(vec![], false);
        }
        assert!(egui::Popup::is_any_open(&ctx));
        let out = frame(vec![], true);
        let labels = boxes(&out.shapes);
        let bounds = |s: &str| {
            labels
                .iter()
                .find(|(x, _)| x == s)
                .unwrap_or_else(|| panic!("no {s}: {labels:?}"))
                .1
        };
        let shortcut = |k| ctx.format_shortcut(&menu_key(k).unwrap());
        for (action, k) in [
            ("Pin", Key::P),
            ("Open on Spotify", Key::O),
            ("Copy link", Key::C),
        ] {
            let a = bounds(action);
            let b = bounds(&shortcut(k));
            assert!(
                a.right() + 2. < b.left()
                    && b.right() <= width as f32
                    && (a.center().y - b.center().y).abs() < 4.,
                "{width} {action}: overlap/overflow: {a:?} {b:?}"
            );
        }
        let copy = bounds("Copy link").center();
        let blocked = frame(
            vec![
                key(Key::O, Modifiers::ALT | Modifiers::CTRL, false),
                key(Key::O, Modifiers::ALT, true),
                release(Key::O, Modifiers::ALT),
            ],
            false,
        );
        assert!(blocked.platform_output.commands.is_empty());
        assert!(egui::Popup::is_any_open(&ctx));
        if method == "blank-account" {
            frame(vec![key(Key::P, Modifiers::ALT, false)], false);
            assert!(
                egui::Popup::is_any_open(&ctx),
                "disabled pin received accelerator"
            );
        }
        let result = if method == "mouse" {
            frame(
                vec![
                    Event::PointerMoved(copy),
                    mouse(copy, PointerButton::Primary, true),
                ],
                false,
            );
            frame(vec![mouse(copy, PointerButton::Primary, false)], false)
        } else if method == "keyboard" {
            frame(vec![key(Key::O, Modifiers::ALT, false)], false)
        } else {
            frame(vec![key(Key::C, Modifiers::ALT, false)], false)
        };
        match method {
            "keyboard" => assert!(
                matches!(result.platform_output.commands.as_slice(), [OutputCommand::OpenUrl(u)] if u.url==URL),
                "output={:?}",
                result.platform_output.commands
            ),
            _ => assert!(
                matches!(result.platform_output.commands.as_slice(), [OutputCommand::CopyText(t)] if t==URL)
            ),
        }
        assert!(!egui::Popup::is_any_open(&ctx));
    }
}
