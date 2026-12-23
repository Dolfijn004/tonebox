//! Layout and materials of three Spicetify ports. No DOM, remote code or networking.
use eframe::egui::{self, Color32, Painter, Rect, Stroke, Vec2, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skin {
    Dribbblish,
    Turntable,
    Flow,
}
pub fn skin(name: &str) -> Option<Skin> {
    let n = name
        .trim()
        .strip_prefix("Marketplace: ")
        .unwrap_or(name.trim());
    match n
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "dribbblish" => Some(Skin::Dribbblish),
        "turntable" => Some(Skin::Turntable),
        "flow" => Some(Skin::Flow),
        _ => None,
    }
}
/// Flow's upstream CSS sets the rightmost player to 15vw, 200px on the older client.
/// Reserve 780 points for library, content and native controls; short windows use the regular player.
pub fn flow_width(size: Vec2) -> Option<f32> {
    (size.x >= 1024.0 && size.y >= 650.0).then(|| (size.x * 0.15).clamp(164.0, 220.0))
}
/// Colours of the five real Flow gradient schemes, from the pinned color.ini.
pub fn flow_gradient(name: &str) -> [Color32; 2] {
    let a = match name.to_ascii_lowercase().as_str() {
        "green" => [0x9bb78e, 0xb7cfac],
        "silver" => [0xb7bbbd, 0xd3d8db],
        "violet" => [0xb9adc4, 0xd4cade],
        "ocean" => [0x9cb9ba, 0xc1d5d6],
        _ => [0xebaf98, 0xf5d4b7],
    };
    a.map(|v| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}
pub fn gradient(p: &Painter, r: Rect, colors: [Color32; 2]) {
    let mut m = egui::Mesh::default();
    for (pt, c) in [
        (r.left_top(), colors[0]),
        (r.right_top(), colors[0]),
        (r.right_bottom(), colors[1]),
        (r.left_bottom(), colors[1]),
    ] {
        m.colored_vertex(pt, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}
/// A square, undistorted jacket sitting next to a partly visible physical record. Upstream
/// crops and spins the image itself. The original artwork intentionally stays still and uncropped.
pub fn record_rects(slot: Rect) -> (Rect, Rect) {
    let w = slot.width().min(slot.height() * 1.45).max(0.0);
    let s = w / 1.45;
    let r = Rect::from_center_size(slot.center(), vec2(w, s));
    (
        Rect::from_min_size(r.min, Vec2::splat(s)),
        Rect::from_min_size(pos2(r.right() - s, r.top()), Vec2::splat(s)),
    )
}
pub fn record_phase(ms: f64) -> f32 {
    if ms.is_finite() {
        (ms.rem_euclid(24_000.0) / 24_000.0) as f32 * std::f32::consts::TAU
    } else {
        0.0
    }
}
/// Synthetic grooves, label and glints; no upstream bitmap, no album pixels sampled.
pub fn vinyl(p: &Painter, r: Rect, phase: f32, accent: Color32) {
    let c = r.center();
    let rad = r.width() / 2.0;
    p.circle_filled(c, rad, Color32::from_gray(21));
    let n = (rad / 4.0).clamp(3.0, 18.0) as usize;
    for k in 0..n {
        let f = 0.46 + 0.5 * k as f32 / n as f32;
        p.circle_stroke(
            c,
            rad * f,
            Stroke::new(
                (rad * 0.008).max(0.5),
                Color32::from_gray(48 + (k % 3) as u8 * 6),
            ),
        );
    }
    for a in [phase, phase + std::f32::consts::PI] {
        let v = vec2(a.cos(), a.sin());
        p.line_segment(
            [c + v * rad * 0.48, c + v * rad * 0.9],
            Stroke::new((rad * 0.032).max(0.8), Color32::from_gray(100)),
        );
    }
    p.circle_filled(c, rad * 0.36, accent);
    p.circle_filled(c, rad * 0.055, Color32::from_gray(15));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_theme_families_no_regression_on_lookalikes() {
        for s in ["Dribbblish", "Marketplace: Dribbblish", "Dribbblish Lime"] {
            assert_eq!(skin(s), Some(Skin::Dribbblish));
        }
        assert_eq!(skin("Flow Silver"), Some(Skin::Flow));
        assert_eq!(skin("Flowery"), None);
        assert_eq!(skin("urn:turntable"), None);
        assert_eq!(skin("Turntable"), Some(Skin::Turntable));
    }
    #[test]
    fn native_record_stays_square_full_and_inside_at_compact_and_theater_sizes() {
        for size in [vec2(56., 56.), vec2(256., 256.), vec2(450., 240.)] {
            let full = Rect::from_min_size(pos2(0., 0.), size);
            let (j, d) = record_rects(full);
            for r in [j, d] {
                assert!((r.width() - r.height()).abs() < 0.001);
                assert!(full.expand(0.01).contains_rect(r));
            }
            assert!(d.right() > j.right() + j.width() * 0.43);
            assert!(d.left() < j.right());
        }
        assert_eq!(record_phase(24_000.), 0.);
        assert_eq!(record_phase(f64::NAN), 0.);
        assert!((record_phase(6_000.) - std::f32::consts::FRAC_PI_2).abs() < 0.001);
    }
    #[test]
    fn flow_only_uses_rail_where_the_remaining_content_fits() {
        assert_eq!(flow_width(vec2(800., 720.)), None);
        assert_eq!(flow_width(vec2(1280., 550.)), None);
        for w in [1024., 1280., 1920.] {
            let rail = flow_width(vec2(w, 720.)).unwrap();
            assert!(w - rail >= 780.);
        }
        assert_ne!(flow_gradient("green"), flow_gradient("ocean"));
        assert_eq!(flow_gradient("Silver")[0], Color32::from_rgb(183, 187, 189));
    }
}

/// Keep the five original gradient stops; map ToneBox-only control surfaces and text so that
/// the upstream pastel themes do not inherit charcoal buttons or low-contrast placeholder ink.
/// Called before personal custom.css is overlaid, never mutates the downloaded source palettes.
pub fn readable_flow(p: &mut crate::spicetify::Palette, scheme: &str) {
    use crate::ui_kit::mix;
    let [top, bottom] = flow_gradient(scheme);
    let main = p.get("main");
    let card = mix(main, bottom, 0.28);
    let elevated = mix(main, top, 0.30);
    let highlight = mix(main, top, 0.55);
    let hover = mix(main, top, 0.69);
    let bg = [top, bottom, main, card, elevated, highlight, hover];
    let best = |candidate: Color32, bgs: &[Color32], target: f32| {
        let minimum = |c| {
            bgs.iter()
                .map(|b| crate::fullscreen::contrast(c, *b))
                .fold(f32::INFINITY, f32::min)
        };
        if minimum(candidate) >= target {
            return candidate;
        }
        let ink = if minimum(Color32::BLACK) > minimum(Color32::WHITE) {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        for i in 1..=64 {
            let c = mix(candidate, ink, i as f32 / 64.);
            if minimum(c) >= target {
                return c;
            }
        }
        ink
    };
    let tx = best(p.get("text"), &bg, 7.);
    let sub = best(p.get("subtext"), &bg, 4.7);
    let active = best(p.get("button-active"), &bg, 4.7);
    for (k, v) in [
        ("text", tx),
        ("subtext", sub),
        ("main-elevated", elevated),
        ("card", card),
        ("highlight", highlight),
        ("highlight-elevated", hover),
        ("selected-row", highlight),
        ("tab-active", hover),
        ("button", active),
        ("accent", active),
        ("button-active", tx),
        ("accent-active", tx),
        ("border-inactive", mix(sub, main, 0.25)),
    ] {
        p.colors.insert(k.to_owned(), v);
    }
}

#[cfg(test)]
mod readable_tests {
    use super::*;
    use crate::spicetify::{Palette, parse_hex};
    #[test]
    fn all_five_flow_schemes_keep_primary_and_secondary_ink_readable_on_all_native_surfaces() {
        let raw = include_str!("../../themes/drastic/Flow/color.ini");
        for block in raw.split('[').skip(1) {
            let (scheme, fields) = block.split_once(']').unwrap();
            let mut p = Palette::default_dark();
            for line in fields.lines() {
                if let Some((k, v)) = line.split_once('=')
                    && let Some(c) = parse_hex(v.trim())
                {
                    p.colors.insert(k.trim().to_owned(), c);
                }
            }
            readable_flow(&mut p, scheme);
            let mut bgs = flow_gradient(scheme).to_vec();
            for name in [
                "main",
                "sidebar",
                "card",
                "main-elevated",
                "highlight",
                "highlight-elevated",
            ] {
                bgs.push(p.get(name));
            }
            for bg in bgs {
                for (k, min) in [("text", 7.), ("subtext", 4.5), ("accent", 4.5)] {
                    let v = crate::fullscreen::contrast(p.get(k), bg);
                    assert!(v >= min, "{scheme} {k} on {bg:?}: {v}, expected {min}");
                }
            }
        }
    }
}
