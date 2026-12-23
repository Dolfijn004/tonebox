//! Only consume the already decoded cover for this playback state. This code cannot request,
//! persist, or reveal an image. Pending/missing art falls straight back to neutral.
use super::*;
use crate::themes::album_dynamic as dynamic;

impl TonApp {
    pub(super) fn update_album_dynamic(&mut self, ctx: &egui::Context) {
        if self.settings.builtin != dynamic::NAME {
            self.album_sample = None;
            return;
        }
        let sample = if !self.have_state || self.state.ad || self.state.uri.is_empty() {
            None
        } else {
            self.images.cached_tint(&self.state.img)
        };
        if self.album_sample == Some(sample) {
            return;
        }
        self.album_sample = Some(sample);
        self.pal = dynamic::resolve(sample, &self.css_info.colors, &self.script_colors);
        self.set_palette_visuals(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::Primitive;
    use image::{Rgb, RgbImage};
    use std::collections::HashMap;
    use std::mem::ManuallyDrop;
    fn cover(path: &std::path::Path, base: [u8; 3], paint: [u8; 3]) {
        let mut image = RgbImage::from_pixel(112, 112, Rgb(base));
        for y in 0..112 {
            for x in 0..112 {
                if (x as f32 - 55.).hypot(y as f32 - 54.) < 28. || ((y / 5 + x / 8) % 23 == 0) {
                    image.put_pixel(x, y, Rgb(paint));
                }
            }
        }
        image.save(path).unwrap();
    }
    fn load(app: &mut TonApp, ctx: &egui::Context, key: &str) {
        // Simulates the native player's existing request; the theme does not make it.
        app.images.get(key);
        for _ in 0..300 {
            app.images.pump(ctx);
            if app.images.cached_tint(key).is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("normal image pipeline did not populate local fixture");
    }
    #[test]
    fn rapid_switch_no_cover_and_two_native_viewport_renders() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let fallback = fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        fonts
            .families
            .insert(egui::FontFamily::Name("bold".into()), fallback);
        ctx.set_fonts(fonts);
        let mut a = ManuallyDrop::new(TonApp::test_app(&ctx));
        a.settings.builtin = dynamic::NAME.into();
        let dir = std::env::temp_dir().join(format!("tonebox-dynamic-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Fresh original test artwork; never touch a Spotify account or user's library.
        let warm = dir.join("apricot-orbit.png");
        let cool = dir.join("neon-tide.png");
        cover(&warm, [246, 211, 143], [184, 60, 37]);
        cover(&cool, [14, 37, 77], [41, 211, 205]);
        let warm = warm.to_str().unwrap();
        let cool = cool.to_str().unwrap();
        let artist = crate::bridge::Named {
            name: "Synthetic Duo".into(),
            ..Default::default()
        };
        let collection = "spotify:album:fixture";
        a.route = Route::Open(collection.into());
        a.have_state = true;
        a.state.artists = vec![artist.clone()];
        a.state.name = "Apricot Orbit".into();
        a.state.dur = 195000.;
        a.state.pos = 45000.;
        a.state.can_seek = true;
        a.state.uri = "spotify:track:synthetic1".into();
        a.state.img = warm.into();
        load(&mut a, &ctx, warm);
        a.update_album_dynamic(&ctx);
        let warm_colors = a.pal.colors.clone();
        a.state.uri = "spotify:track:synthetic2".into();
        a.state.img = cool.into();
        a.update_album_dynamic(&ctx);
        assert_eq!(a.pal.colors, dynamic::THEMES[0].palette().colors);
        assert_eq!(
            a.images.pending(),
            0,
            "theme must not schedule an image request"
        );
        // Finishing A cannot color B, even when A is cached and B is unavailable.
        assert!(a.images.cached_tint(warm).is_some());
        a.update_album_dynamic(&ctx);
        assert_ne!(a.pal.colors, warm_colors);
        load(&mut a, &ctx, cool);
        a.update_album_dynamic(&ctx);
        let cool_colors = a.pal.colors.clone();
        assert_ne!(warm_colors, cool_colors);
        let mut tex: HashMap<egui::TextureId, egui::ColorImage> = HashMap::new();
        for (key, name, w, h) in [
            (warm, "apricot-desktop", 1152u32, 680u32),
            (cool, "neon-desktop", 1152, 680),
            (cool, "neon-compact", 900, 610),
        ] {
            a.state.img = key.into();
            a.state.name = if key == warm {
                "Apricot Orbit".into()
            } else {
                "Neon Tide".into()
            };
            let title = a.state.name.clone();
            a.update_album_dynamic(&ctx);
            let tracks = vec![
                "Orbit Line",
                "After the Tide",
                "Drift Current",
                "Amber Light",
            ]
            .into_iter()
            .map(|n| Track {
                name: n.into(),
                artists: vec![artist.clone()],
                uri: format!("spotify:track:fixture{}", n.len()),
                img: key.into(),
                ms: 150000.,
                playable: true,
                ..Default::default()
            })
            .collect::<Vec<_>>();
            a.pages.insert(
                collection.into(),
                PageData::Ready(Collection {
                    name: title,
                    img: key.into(),
                    sub: "Album".into(),
                    owner: "Synthetic Duo".into(),
                    tracks,
                    ctx: collection.into(),
                    ..Default::default()
                }),
            );
            let p = a.pal.colors.clone();
            let mut rendered = None;
            // The same cache, font atlas and playback state span all three viewport draws.
            for i in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(w as f32, h as f32),
                    )),
                    time: Some((8 + i) as f64),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| {
                    ui.painter().rect_filled(ui.max_rect(), 0., a.c("sidebar"));
                    egui::Panel::bottom("dynamic-real-bar")
                        .exact_size(85.)
                        .show(ui, |ui| a.player_bar(ui));
                    egui::CentralPanel::default()
                        .frame(Frame::new().fill(a.c("main")).inner_margin(10.))
                        .show(ui, |ui| a.main_view(ui));
                });
                for (id, deltas) in std::mem::take(&mut out.textures_delta.set) {
                    for delta in deltas {
                        let egui::ImageData::Color(im) = delta.image;
                        if let Some([x, y]) = delta.pos {
                            if let Some(t) = tex.get_mut(&id) {
                                let t: &mut egui::ColorImage = t;
                                for j in 0..im.height() {
                                    for k in 0..im.width() {
                                        t[(x + k, y + j)] = im[(k, j)];
                                    }
                                }
                            }
                        } else {
                            tex.insert(id, (*im).clone());
                        }
                    }
                }
                if i == 2 {
                    let mesh = ctx.tessellate(out.shapes, out.pixels_per_point);
                    assert!(mesh.len() > 3);
                    rendered = Some(raster(w, h, &tex, mesh));
                }
            }
            let img = rendered.unwrap();
            assert_eq!(img.dimensions(), (w, h));
            assert_eq!(
                a.pal.colors, p,
                "resize must not choose a different album palette"
            );
            let (lo, hi) = img
                .pixels()
                .map(|p| p[0] as i16 + p[1] as i16 + p[2] as i16)
                .fold((765, 0), |(lo, hi), v| (lo.min(v), hi.max(v)));
            assert!(hi - lo > 300, "native scene painted no visible content");
            if let Some(out) = std::env::var_os("TONEBOX_DYNAMIC_FIXTURES") {
                let out = PathBuf::from(out);
                std::fs::create_dir_all(&out).unwrap();
                img.save(out.join(format!("dynamic-{name}.png"))).unwrap();
            }
        }
        a.state.ad = true;
        a.update_album_dynamic(&ctx);
        assert_eq!(
            a.pal.colors,
            dynamic::THEMES[0].palette().colors,
            "ads are not albums, even if the player retained artwork"
        );
        a.state.ad = false;
        a.state.img.clear();
        a.update_album_dynamic(&ctx);
        assert_eq!(a.pal.colors, dynamic::THEMES[0].palette().colors);
        a.settings.builtin = "Dribbblish Lime".into();
        a.pal = crate::themes::find("Dribbblish Lime").unwrap().palette();
        let static_colors = a.pal.colors.clone();
        a.state.img = warm.into();
        a.update_album_dynamic(&ctx);
        assert_eq!(a.pal.colors, static_colors);
        let _ = std::fs::remove_file(warm);
        let _ = std::fs::remove_file(cool);
        let _ = std::fs::remove_dir(&dir);
    }
    // CPU reference rasterizer for egui's premultiplied meshes. Covers the native shapes, clip rects,
    // font atlas and RGBA textures used by our fixture; not a GPU/display-driver acceptance test.
    fn raster(
        w: u32,
        h: u32,
        tex: &HashMap<egui::TextureId, egui::ColorImage>,
        shapes: Vec<egui::ClippedPrimitive>,
    ) -> image::RgbImage {
        let mut dst = image::RgbImage::new(w, h);
        for clipped in shapes {
            let Primitive::Mesh(mesh) = clipped.primitive else {
                continue;
            };
            let Some(t) = tex.get(&mesh.texture_id) else {
                continue;
            };
            for ix in mesh.indices.chunks_exact(3) {
                let vs = [
                    mesh.vertices[ix[0] as usize],
                    mesh.vertices[ix[1] as usize],
                    mesh.vertices[ix[2] as usize],
                ];
                let [a, b, c] = vs.map(|v| v.pos);
                let cross = |v: Vec2, u: Vec2| v.x * u.y - v.y * u.x;
                let area = cross(b - a, c - a);
                if area.abs() < 0.00001 {
                    continue;
                }
                let rect = Rect::from_min_max(a.min(b).min(c), a.max(b).max(c))
                    .intersect(clipped.clip_rect)
                    .intersect(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(w as f32, h as f32),
                    ));
                if !rect.is_positive() {
                    continue;
                }
                for y in rect.top().floor() as u32..(rect.bottom().ceil() as u32).min(h) {
                    for x in rect.left().floor() as u32..(rect.right().ceil() as u32).min(w) {
                        let p = pos2(x as f32 + 0.5, y as f32 + 0.5);
                        let f = cross(b - p, c - p) / area;
                        let g = cross(c - p, a - p) / area;
                        let z = 1. - f - g;
                        if f < 0. || g < 0. || z < 0. {
                            continue;
                        }
                        let bary = [f, g, z];
                        let interp = |u: [f32; 3]| bary[0] * u[0] + bary[1] * u[1] + bary[2] * u[2];
                        let ux = (interp(vs.map(|v| v.uv.x)) * t.width() as f32 - 0.5)
                            .clamp(0., t.width() as f32 - 1.);
                        let uy = (interp(vs.map(|v| v.uv.y)) * t.height() as f32 - 0.5)
                            .clamp(0., t.height() as f32 - 1.);
                        let tx = ux as usize;
                        let ty = uy as usize;
                        let x1 = (tx + 1).min(t.width() - 1);
                        let y1 = (ty + 1).min(t.height() - 1);
                        let fx = ux.fract();
                        let fy = uy.fract();
                        let samples = [
                            t[(tx, ty)].to_array(),
                            t[(x1, ty)].to_array(),
                            t[(tx, y1)].to_array(),
                            t[(x1, y1)].to_array(),
                        ];
                        let channel = |i: usize| {
                            let val = (samples[0][i] as f32 * (1. - fx)
                                + samples[1][i] as f32 * fx)
                                * (1. - fy)
                                + (samples[2][i] as f32 * (1. - fx) + samples[3][i] as f32 * fx)
                                    * fy;
                            interp(vs.map(|v| v.color.to_array()[i] as f32)) * val / 255.
                        };
                        let alpha = channel(3) / 255.;
                        let d = dst.get_pixel_mut(x, y);
                        for i in 0..3 {
                            d[i] = (channel(i) + d[i] as f32 * (1. - alpha)).clamp(0., 255.) as u8;
                        }
                    }
                }
            }
        }
        dst
    }
}
