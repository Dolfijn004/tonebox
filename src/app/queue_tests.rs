use super::*;

fn queue_track(uri: &str, name: &str, artist: &str, artist_uri: &str) -> Track {
    Track {
        uri: uri.into(),
        uid: format!("uid-{uri}"),
        name: name.into(),
        artists: vec![crate::bridge::Named { name: artist.into(), uri: artist_uri.into() }],
        album: crate::bridge::Named { name: "Night Drive".into(), uri: "spotify:album:n".into() },
        ms: 200_000.0,
        ..Default::default()
    }
}

fn queue_app(ctx: &egui::Context) -> TonApp {
    let mut app = TonApp::test_app(ctx);
    app.have_state = true;
    app.state = PlayerState {
        uri: "spotify:track:now".into(),
        name: "Now Song".into(),
        artists: vec![crate::bridge::Named { name: "Now Artist".into(), uri: "spotify:artist:now".into() }],
        ctx: "spotify:playlist:ctx".into(),
        ..Default::default()
    };
    app.queue = vec![
        queue_track("spotify:track:pressure", "Pressure", "MIESS", "spotify:artist:miess"),
        queue_track("spotify:track:next", "Next Song", "Next Artist", "spotify:artist:next"),
    ];
    let mut liked = Collection::default();
    liked.ctx = LIKED.into();
    app.pages.insert(LIKED.into(), PageData::Ready(liked));
    app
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

fn collect_text_pos(shape: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
    match shape {
        egui::Shape::Text(t) => {
            let size = t.galley.size();
            out.push((t.galley.text().to_string(), t.pos + egui::vec2(size.x * 0.5, size.y * 0.5)));
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_text_pos(s, out);
            }
        }
        _ => {}
    }
}

#[test]
fn move_queue_item_reorders_and_rejects_bad_indices() {
    let mut queue = vec![
        queue_track("spotify:track:a", "A", "Artist", "spotify:artist:a"),
        queue_track("spotify:track:b", "B", "Artist", "spotify:artist:a"),
        queue_track("spotify:track:c", "C", "Artist", "spotify:artist:a"),
    ];
    assert!(move_queue_item(&mut queue, 0, 2));
    assert_eq!(queue.iter().map(|t| t.uri.as_str()).collect::<Vec<_>>(), ["spotify:track:b", "spotify:track:c", "spotify:track:a"]);
    assert!(move_queue_item(&mut queue, 2, 0));
    assert_eq!(queue.iter().map(|t| t.uri.as_str()).collect::<Vec<_>>(), ["spotify:track:a", "spotify:track:b", "spotify:track:c"]);
    assert!(!move_queue_item(&mut queue, 1, 1));
    assert!(!move_queue_item(&mut queue, 5, 0));
    assert!(!move_queue_item(&mut queue, 0, 5));
    let arg = queue_reorder_arg(&queue);
    assert_eq!(arg["items"][0]["uri"], "spotify:track:a");
    assert_eq!(arg["items"][0]["uid"], "uid-spotify:track:a");
    assert_eq!(arg["items"].as_array().map(|a| a.len()), Some(3));
}

#[test]
fn right_click_on_queue_row_and_remove_button_opens_the_shared_song_menu() {
    use egui::{Event, PointerButton, Pos2, RawInput};
    let expected = [
        "Play",
        "Play next",
        "Add to queue",
        "Add to playlist",
        "Save to your Liked Songs",
        "Go to album",
        "Go to artist",
        "Copy song link",
    ];
    for target in ["body", "remove"] {
        let ctx = egui::Context::default();
        let mut app = queue_app(&ctx);
        let mut panel = Rect::NOTHING;
        let mut time = 0.0;
        let mut frame = |events: Vec<Event>, app: &mut TonApp, panel: &mut Rect| {
            time += 0.1;
            let mut raw = RawInput::default();
            raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0)));
            raw.time = Some(time);
            raw.events = events;
            ctx.run_ui(raw, |ui| {
                egui::Panel::right("queue-test").exact_size(320.0).frame(Frame::NONE).show(ui, |ui| {
                    *panel = ui.max_rect();
                    let w = ui.available_width();
                    app.queue_list(ui, w);
                });
            })
        };
        frame(vec![], &mut app, &mut panel);
        let out = frame(vec![], &mut app, &mut panel);
        let mut items = Vec::new();
        for clipped in &out.shapes {
            collect_text_pos(&clipped.shape, &mut items);
        }
        let Some(title_pos) = items.iter().find(|(t, _)| t == "Pressure").map(|(_, p)| *p) else {
            panic!("{target}: queue row title was not drawn");
        };
        let p = if target == "body" { title_pos } else { pos2(panel.right() - 14.0, title_pos.y) };
        for _ in 0..8 {
            frame(vec![Event::PointerMoved(p)], &mut app, &mut panel);
        }
        frame(vec![Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Default::default() }], &mut app, &mut panel);
        frame(vec![Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Default::default() }], &mut app, &mut panel);
        assert!(egui::Popup::is_any_open(&ctx), "{target}: no context menu");
        let out = frame(vec![Event::PointerMoved(p)], &mut app, &mut panel);
        let mut labels = Vec::new();
        for clipped in &out.shapes {
            collect_texts(&clipped.shape, &mut labels);
        }
        for label in expected {
            assert!(labels.iter().any(|l| l == label), "{target}: menu is missing {label:?}; got {labels:?}");
        }
        frame(vec![Event::PointerMoved(p)], &mut app, &mut panel);
        assert!(egui::Popup::is_any_open(&ctx), "{target}: menu closed on the next frame");
    }
}

#[test]
fn clear_queue_button_empties_the_list_and_sends_the_command() {
    use egui::{Event, PointerButton, Pos2, RawInput};
    let ctx = egui::Context::default();
    let mut app = queue_app(&ctx);
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
    let (_evt_tx, evt_rx) = std::sync::mpsc::channel();
    app.bridge = Bridge { tx: cmd_tx, rx: evt_rx };
    let mut time = 0.0;
    let mut frame = |events: Vec<Event>, app: &mut TonApp| {
        time += 0.1;
        let mut raw = RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0)));
        raw.time = Some(time);
        raw.events = events;
        ctx.run_ui(raw, |ui| {
            egui::Panel::right("queue-clear-test").exact_size(320.0).frame(Frame::NONE).show(ui, |ui| {
                let w = ui.available_width();
                app.queue_list(ui, w);
            });
        })
    };
    frame(vec![], &mut app);
    let out = frame(vec![], &mut app);
    let mut items = Vec::new();
    for clipped in &out.shapes {
        collect_text_pos(&clipped.shape, &mut items);
    }
    let Some(p) = items.iter().find(|(t, _)| t == "Clear queue").map(|(_, p)| *p) else {
        panic!("Clear queue control was not drawn");
    };
    for _ in 0..8 {
        frame(vec![Event::PointerMoved(p)], &mut app);
    }
    frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }], &mut app);
    frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }], &mut app);
    frame(vec![Event::PointerMoved(p)], &mut app);
    let sent: Vec<_> = cmd_rx.try_iter().collect();
    assert!(app.queue.is_empty(), "local queue was not cleared");
    assert!(sent.iter().any(|c| matches!(c, Cmd::Control("queueClear", v) if v.is_null())), "queueClear not sent: {sent:?}");
}

#[test]
fn dragging_a_queue_row_onto_another_reorders_and_sends_the_order() {
    use egui::{Event, PointerButton, Pos2, RawInput};
    let ctx = egui::Context::default();
    let mut app = queue_app(&ctx);
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel();
    let (_evt_tx, evt_rx) = std::sync::mpsc::channel();
    app.bridge = Bridge { tx: cmd_tx, rx: evt_rx };
    let mut panel = Rect::NOTHING;
    let mut time = 0.0;
    let mut frame = |events: Vec<Event>, app: &mut TonApp, panel: &mut Rect| {
        time += 0.1;
        let mut raw = RawInput::default();
        raw.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0)));
        raw.time = Some(time);
        raw.events = events;
        ctx.run_ui(raw, |ui| {
            egui::Panel::right("queue-drag-test").exact_size(320.0).frame(Frame::NONE).show(ui, |ui| {
                *panel = ui.max_rect();
                let w = ui.available_width();
                app.queue_list(ui, w);
            });
        })
    };
    frame(vec![], &mut app, &mut panel);
    let out = frame(vec![], &mut app, &mut panel);
    let mut items = Vec::new();
    for clipped in &out.shapes {
        collect_text_pos(&clipped.shape, &mut items);
    }
    let pos_of = |name: &str| items.iter().find(|(t, _)| t == name).map(|(_, p)| *p).unwrap_or_else(|| panic!("{name} not drawn"));
    let start = pos_of("Pressure");
    let end = pos_of("Next Song");
    for _ in 0..8 {
        frame(vec![Event::PointerMoved(start)], &mut app, &mut panel);
    }
    frame(vec![Event::PointerButton { pos: start, button: PointerButton::Primary, pressed: true, modifiers: Default::default() }], &mut app, &mut panel);
    for i in 1..=12 {
        let t = i as f32 / 12.0;
        let p = pos2(start.x + (end.x - start.x) * t, start.y + (end.y - start.y) * t);
        frame(vec![Event::PointerMoved(p)], &mut app, &mut panel);
    }
    frame(vec![Event::PointerButton { pos: end, button: PointerButton::Primary, pressed: false, modifiers: Default::default() }], &mut app, &mut panel);
    frame(vec![Event::PointerMoved(end)], &mut app, &mut panel);
    assert_eq!(app.queue.iter().map(|t| t.uri.as_str()).collect::<Vec<_>>(), ["spotify:track:next", "spotify:track:pressure"], "queue did not reorder on drag");
    let sent: Vec<_> = cmd_rx.try_iter().collect();
    assert!(sent.iter().any(|c| matches!(c, Cmd::Control("queueReorder", v) if v["items"][0]["uri"] == "spotify:track:next" && v["items"][1]["uri"] == "spotify:track:pressure")), "queueReorder not sent: {sent:?}");
}
