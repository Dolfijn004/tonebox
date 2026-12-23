use super::*;
use egui::epaint::Shape as S;

// Exercise the same native workspace used by eframe::App::ui, with offline data
// and no user preferences, Spotify engine, browser, or GPU context.
fn painted<'a>(shapes: &'a [egui::epaint::ClippedShape]) -> Vec<&'a S> {
    fn visit<'a>(s: &'a S, out: &mut Vec<&'a S>) {
        if let S::Vec(xs) = s {
            for x in xs {
                visit(x, out)
            }
        } else {
            out.push(s)
        }
    }
    let mut list = Vec::new();
    for x in shapes {
        visit(&x.shape, &mut list)
    }
    list
}

#[test]
fn marketplace_window_alignment_in_actual_workspace() {
    let mut names: Vec<_> = crate::themes::catalog::all()
        .iter()
        .map(|e| crate::themes::catalog::key(e.name))
        .collect();
    names.extend(
        [
            "mcloud",
            "Terminal",
            "Winamp Classic",
            "PioneerVFD",
            "Frutiger Aero (Classic)",
            "Rhythia",
            "Mirage",
            "Retrograde",
            "Dribbblish Dynamic",
        ]
        .into_iter()
        .map(str::to_owned),
    );
    assert_eq!(names.len(), 23);
    let mut measurements = Vec::new();
    let mut transport_missing = Vec::new();
    let evidence = std::env::var_os("TONEBOX_ALIGNMENT_EVIDENCE").map(PathBuf::from);
    for name in &names {
        let ctx = egui::Context::default();
        let mut a = TonApp::test_app(&ctx);
        a.settings.builtin = name.clone();
        let b = a.active_builtin();
        a.pal = b.map(|b| b.palette()).unwrap_or_else(Palette::default_dark);
        if let Some(e) = crate::themes::catalog::selected(name) {
            e.apply("", &mut a.pal);
        }
        a.normalize_flow_palette();
        a.install_style(
            &ctx,
            crate::spicetify::Theme {
                name: name.clone(),
                fonts: b
                    .and_then(|b| b.font)
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
                ..Default::default()
            },
        );
        a.library_loaded = true;
        a.route = Route::Home;
        let cover = "fixture://local-art";
        a.images.fixture_cover(&ctx, cover);
        for (i, (kind, n)) in [
            ("playlist", "Studio Mix"),
            ("playlist", "Night Radio"),
            ("album", "Meridian Lights"),
            ("album", "Harbour Echoes"),
            ("artist", "Lumen Atlas"),
            ("artist", "Low Orbit"),
        ]
        .into_iter()
        .enumerate()
        {
            a.library.push(Card {
                kind: kind.into(),
                name: n.into(),
                img: cover.into(),
                uri: format!("{kind}:fixture{i}"),
                sub: kind.into(),
                ..Default::default()
            });
        }
        let mut tex = std::collections::HashMap::<egui::TextureId, egui::ColorImage>::new();
        a.have_state = true;
        a.state.name = "Meridian Lights".into();
        a.state.dur = 193000.;
        a.state.pos = 65000.;
        a.state.img = cover.into();
        a.state.artists = vec![crate::bridge::Named {
            name: "Lumen Atlas".into(),
            ..Default::default()
        }];
        a.state.can_seek = true;
        let mut tick = 0.;
        for w in [800., 960., 1440., 1920.] {
            for (left, right) in [(true, false), (true, true), (false, true), (false, false)] {
                a.settings.show_left = left;
                a.settings.show_npv = right;
                for step in 0..2 {
                    tick += 0.15;
                    let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(w, 800.));
                    let out = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(screen),
                            time: Some(tick),
                            ..Default::default()
                        },
                        |ui| {
                            a.workspace_panels(ui);
                        },
                    );
                    if name == "mcloud" && evidence.is_some() {
                        for (id, deltas) in &out.textures_delta.set {
                            for delta in deltas {
                                let egui::ImageData::Color(im) = &delta.image;
                                if let Some([x, y]) = delta.pos {
                                    let t = tex.get_mut(id).unwrap();
                                    for j in 0..im.height() {
                                        for k in 0..im.width() {
                                            t[(x + k, y + j)] = im[(k, j)];
                                        }
                                    }
                                } else {
                                    tex.insert(*id, (**im).clone());
                                }
                            }
                        }
                        if let Some(path) = &evidence
                            && step == 1
                            && w == 1440.
                            && left
                            && !right
                        {
                            let meshes = ctx.tessellate(out.shapes.clone(), out.pixels_per_point);
                            super::marketplace_capture::raster(w as u32, 800, &tex, meshes)
                                .save(path)
                                .unwrap();
                        }
                    }
                    if step != 1 {
                        continue;
                    }
                    let shapes = painted(&out.shapes);
                    let search = shapes
                        .iter()
                        .find_map(|s| match s {
                            S::Rect(r)
                                if r.rect.top() < 80.
                                    && r.rect.top() >= 0.
                                    && (r.rect.height() - 48.).abs() < 0.1
                                    && r.rect.width() > 150. =>
                            {
                                Some(r.rect)
                            }
                            _ => None,
                        })
                        .expect(&format!("{name} native nav search missing at {w}"));
                    // Navigation is intentionally one unit: 48pt Home + 8pt + Search.
                    let nav =
                        Rect::from_min_max(pos2(search.left() - 56., search.top()), search.max);
                    assert!(
                        (nav.center().x - screen.center().x).abs() < 0.6,
                        "{name} nav off-center at {w}: {nav:?}"
                    );
                    assert!(screen.contains_rect(nav));
                    if !a.mcloud_on()
                        && a.external_height().is_none()
                        && !a.broad_transport_type()
                        && !crate::themes::marketplace::docked(
                            a.render_profile(),
                            w,
                            screen.height(),
                        )
                        && !(a.drastic_skin() == Some(crate::themes::drastic::Skin::Flow)
                            && crate::themes::drastic::flow_width(screen.size()).is_some())
                    {
                        let circles: Vec<_> = shapes
                            .iter()
                            .filter_map(|s| match s {
                                S::Circle(c) if c.center.y > screen.bottom() - 110. => {
                                    Some((c.center, c.radius))
                                }
                                _ => None,
                            })
                            .collect();
                        if !circles.iter().any(|(c, r)| {
                            (r - 16.).abs() < 0.6 && (c.x - screen.center().x).abs() < 0.6
                        }) {
                            transport_missing.push(format!("{name}@{w}: {circles:?}"));
                        }
                    }
                    if a.broad_transport_type() {
                        // BurntSienna/SharkBlue deliberately draw a bare triangle at Play, not a circle.
                        let play=shapes.iter().any(|s|matches!(s,S::Path(p) if p.closed && p.points.len()==3 &&
                            p.points[0].y>screen.bottom()-110. && (p.points[0].x+6.-screen.center().x).abs()<0.6 &&
                            ((p.points[2].y-p.points[0].y).abs()-20.16).abs()<0.6));
                        assert!(play, "bare {name} transport not centered at {w}");
                    }
                    if name == "mcloud" {
                        let dock = shapes.iter().find_map(|s| match s {
                            S::Rect(r)
                                if r.rect.top() > 500.
                                    && (r.rect.height() - 54.).abs() < 0.1
                                    && r.rect.width() >= 460.
                                    && r.corner_radius.nw == 27 =>
                            {
                                Some(r.rect)
                            }
                            _ => None,
                        });
                        if let Some(d) = dock {
                            assert!(screen.contains_rect(d));
                            assert!(shapes.iter().any(|s|matches!(s,S::Text(t) if t.galley.text()=="Meridian Lights" && d.contains(t.pos))),"title absent from mcloud player");
                            assert!(shapes.iter().any(|s|matches!(s,S::Text(t) if t.galley.text()=="Lumen Atlas" && d.contains(t.pos))),"artist absent from mcloud player");
                            measurements.push((
                                w,
                                left,
                                right,
                                d.center().x,
                                (d.center().x - screen.center().x).abs(),
                            ));
                        }
                        assert!(dock.is_some(), "usable window lost its capsule");
                    }
                }
            }
        }
    }
    eprintln!("mcloud samples: {measurements:?}");
    assert!(
        transport_missing.is_empty(),
        "unrecognized standard transport(s): {:?}",
        transport_missing.iter().take(6).collect::<Vec<_>>()
    );
    assert!(
        measurements.iter().all(|m| m.4 <= 0.6),
        "mcloud was centered on the residual content area, not the window"
    );
}
// The Marketplace picker swaps the palette in place, without a restart. The one-row top bar reads
// the same palette every frame, so it must follow that switch. Opt-in raster output with
// TONEBOX_TOPBAR_LIVE=<dir>; no engine, profile or browser is involved.
#[test]
fn topbar_follows_a_live_theme_switch() {
    let ctx = egui::Context::default();
    let mut a = TonApp::test_app(&ctx);
    a.library_loaded = true;
    a.route = Route::Home;
    let mut tops = Vec::new();
    let mut tex = std::collections::HashMap::<egui::TextureId, egui::ColorImage>::new();
    for (i, (name, scheme)) in [("Marketplace: Ziro", ""), ("Marketplace: Flow", "Ocean"), ("Marketplace: BurntSienna", "")].into_iter().enumerate() {
        a.settings.builtin = name.into();
        a.settings.scheme = scheme.into();
        let b = a.active_builtin();
        a.pal = b.map(|b| b.palette()).unwrap_or_else(Palette::default_dark);
        if let Some(e) = crate::themes::catalog::selected(name) {
            e.apply(scheme, &mut a.pal);
        }
        a.normalize_flow_palette();
        a.install_style(
            &ctx,
            crate::spicetify::Theme {
                name: name.into(),
                fonts: b.and_then(|b| b.font).into_iter().map(str::to_string).collect(),
                ..Default::default()
            },
        );
        let mut shot = None;
        for f in 0..3 {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 800.))),
                    time: Some(1. + i as f64 * 5. + f as f64 * 0.2),
                    ..Default::default()
                },
                |ui| {
                    a.workspace_panels(ui);
                },
            );
            for (id, deltas) in std::mem::take(&mut out.textures_delta.set) {
                for delta in deltas {
                    let egui::ImageData::Color(im) = delta.image;
                    if let Some([x, y]) = delta.pos {
                        let t = tex.get_mut(&id).unwrap();
                        for j in 0..im.height() {
                            for k in 0..im.width() {
                                t[(x + k, y + j)] = im[(k, j)];
                            }
                        }
                    } else {
                        tex.insert(id, (*im).clone());
                    }
                }
            }
            if f == 2 {
                let mesh = ctx.tessellate(out.shapes, out.pixels_per_point);
                let img = super::marketplace_capture::raster(1280, 800, &tex, mesh);
                if let Some(dir) = std::env::var_os("TONEBOX_TOPBAR_LIVE") {
                    let dir = PathBuf::from(dir);
                    std::fs::create_dir_all(&dir).unwrap();
                    img.save(dir.join(format!("live-switch-{}.png", i + 1))).unwrap();
                }
                shot = Some(img.into_raw()[..1280 * 60 * 3].to_vec());
            }
        }
        tops.push(shot.unwrap());
    }
    assert!(tops[0] != tops[1] && tops[1] != tops[2], "top bar did not follow the live theme switch");
}

#[test]
fn narrow_toolbar_keeps_search_clear_of_scripts_and_update() {
    for w in [800., 960., 1440.] {
        let ctx = egui::Context::default();
        let mut a = TonApp::test_app(&ctx);
        a.script_buttons.push(("fixture".into(), "Example".into()));
        a.update_available = Some(crate::updater::ReleaseInfo {
            version: "0.1.99".into(),
            title: String::new(),
            changelog: String::new(),
            published_at: String::new(),
            html_url: String::new(),
            installer_name: None,
            installer_url: None,
            installer_size: 0,
            sha256_url: None,
        });
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(w, 64.))),
                ..Default::default()
            },
            |ui| a.top_bar(ui),
        );
        let ss = painted(&out.shapes);
        let search = ss
            .iter()
            .find_map(|s| match s {
                S::Rect(r) if (r.rect.height() - 48.).abs() < 0.1 && r.rect.width() > 60. => {
                    Some(r.rect)
                }
                _ => None,
            })
            .unwrap();
        let dot = ss
            .iter()
            .find_map(|s| match s {
                S::Circle(c) if (c.radius - 4.).abs() < 0.1 && c.fill == a.c("accent") => {
                    Some(c.center)
                }
                _ => None,
            })
            .unwrap();
        eprintln!(
            "optional toolbar at {w}: search right {} / first accessory left {}",
            search.right(),
            dot.x - 8.
        );
        assert!(
            search.right() + 4. <= dot.x - 8.,
            "{w}: optional buttons overlay search ({search:?} / {dot:?})"
        );
    }
}

#[test]
fn topbar_logo_scales_with_the_bar_and_stays_centered() {
    for (w, h) in [(1280., TOPBAR_HEIGHT), (800., TOPBAR_HEIGHT), (1280., 48.)] {
        let (logo_x, logo_side, left_controls) =
            TonApp::topbar_left(Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h)));
        assert!((logo_side - h * 0.4375).abs() < 0.001, "{w}x{h}: logo side is not proportional");
        assert!((logo_x - h * 0.21875).abs() < 0.001, "{w}x{h}: left margin is not proportional");
        assert!((left_controls - (logo_x + logo_side + h * 0.15625)).abs() < 0.001,
            "{w}x{h}: back/forward do not follow the logo");
        assert!(left_controls + 32.0 * 2.0 < w / 2.0, "{w}x{h}: left controls do not fit");

        let ctx = egui::Context::default();
        let mut a = TonApp::test_app(&ctx);
        let logo = ctx.load_texture(
            "test-logo",
            egui::ColorImage::from_rgba_unmultiplied([1, 1], &[255, 255, 255, 255]),
            egui::TextureOptions::LINEAR,
        );
        let logo_id = logo.id();
        a.logo = Some(logo);
        let out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h))),
                ..Default::default()
            },
            |ui| a.top_bar(ui),
        );
        let ss = painted(&out.shapes);
        let bounds = ss
            .iter()
            .find_map(|s| match s {
                S::Mesh(m) if m.texture_id == logo_id => {
                    let (mut l, mut t, mut r, mut b) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                    for v in &m.vertices {
                        l = l.min(v.pos.x);
                        t = t.min(v.pos.y);
                        r = r.max(v.pos.x);
                        b = b.max(v.pos.y);
                    }
                    Some(Rect::from_min_max(pos2(l, t), pos2(r, b)))
                }
                _ => None,
            })
            .expect("top bar did not paint the logo");
        assert!((bounds.width() - logo_side).abs() < 0.01, "{w}x{h}: logo width {:?}", bounds);
        assert!((bounds.height() - logo_side).abs() < 0.01, "{w}x{h}: logo height {:?}", bounds);
        assert!((bounds.left() - logo_x).abs() < 0.01, "{w}x{h}: logo x {:?}", bounds);
        assert!((bounds.center().y - h / 2.0).abs() < 0.01, "{w}x{h}: logo not centered vertically");
        if h == TOPBAR_HEIGHT {
            assert!(bounds.width() > 26.0, "{w}: logo is still the old small size ({:?})", bounds);
        }
    }
}
