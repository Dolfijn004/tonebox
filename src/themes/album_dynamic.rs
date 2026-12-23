//! Native adaptation of album-informed Dribbblish Dynamic visuals. No upstream JS or network.
//! A paint-only transformation: derive from the current cached cover, leaving artwork untouched.
use super::{BuiltinTheme, Mood};
use crate::spicetify::Palette;
use eframe::egui::Color32;
use std::collections::BTreeMap;

pub const NAME: &str = "Dribbblish Dynamic";
pub const THEMES: &[BuiltinTheme] = &[BuiltinTheme {
    name: NAME,
    mood: Mood::Colourful,
    origin: "Dribbblish Dynamic by khanhas, harbassan & Julien; native album colours",
    font: None,
    colors: &[
        ("text", "#f4f4f6"),
        ("subtext", "#c1c3c9"),
        ("main", "#17191e"),
        ("sidebar", "#101115"),
        ("main-elevated", "#282b32"),
        ("highlight", "#24272e"),
        ("highlight-elevated", "#32353d"),
        ("card", "#212329"),
        ("button", "#9eddbf"),
        ("button-active", "#b8ecd3"),
        ("accent", "#9eddbf"),
        ("accent-active", "#b8ecd3"),
        ("notification", "#9eddbf"),
        ("notification-error", "#fb868e"),
        ("border-inactive", "#50545f"),
        ("shadow", "#050609"),
    ],
}];

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let c = |x: u8, y: u8| {
        (x as f32 + (y as f32 - x as f32) * t)
            .round()
            .clamp(0., 255.) as u8
    };
    Color32::from_rgb(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
}
fn luminance(c: Color32) -> f32 {
    let l = |v: u8| {
        let v = v as f32 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * l(c.r()) + 0.7152 * l(c.g()) + 0.0722 * l(c.b())
}
pub(super) fn ratio(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
fn readable(seed: Color32, end: Color32, surfaces: &[Color32], target: f32) -> Color32 {
    for s in 0..=48 {
        let v = mix(seed, end, s as f32 / 48.);
        if surfaces.iter().all(|bg| ratio(v, *bg) >= target) {
            return v;
        }
    }
    end
}

pub fn resolve(
    sample: Option<[Color32; 3]>,
    css: &BTreeMap<String, Color32>,
    script: &BTreeMap<String, Color32>,
) -> Palette {
    let mut p = THEMES[0].palette();
    if let Some([dominant, second, third]) = sample {
        // Preserve the cover's temperature even for grey or monochrome art. A concentrated
        // chromatic secondary swatch gives text and controls a useful, recognizable accent.
        let chroma = |c: Color32| c.r().max(c.g()).max(c.b()) - c.r().min(c.g()).min(c.b());
        let mut seed = dominant;
        for c in [second, third] {
            if (chroma(c) as i16) > (chroma(seed) as i16) + 15 {
                seed = c;
            }
        }
        let light = luminance(dominant) > 0.42;
        let base = if light {
            Color32::WHITE
        } else {
            Color32::BLACK
        };
        let ink = if light {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        let group = if light {
            [0.20, 0.12, 0.26, 0.32, 0.34, 0.38]
        } else {
            [0.20, 0.12, 0.27, 0.30, 0.33, 0.38]
        };
        let [main, side, card, elev, high, high_elev] = group.map(|t| mix(base, dominant, t));
        let surfaces = [main, side, card, elev, high, high_elev];
        let text = readable(mix(ink, dominant, 0.08), ink, &surfaces, 7.);
        let sub = readable(mix(ink, dominant, 0.28), ink, &surfaces, 4.5);
        let accent = readable(seed, ink, &surfaces, 4.5);
        let active = readable(mix(accent, ink, 0.15), ink, &surfaces, 4.5);
        for (k, c) in [
            ("text", text),
            ("subtext", sub),
            ("main", main),
            ("sidebar", side),
            ("main-elevated", elev),
            ("highlight", high),
            ("highlight-elevated", high_elev),
            ("card", card),
            ("button", accent),
            ("button-active", active),
            ("accent", accent),
            ("accent-active", active),
            ("notification", accent),
            (
                "notification-error",
                readable(Color32::from_rgb(230, 70, 88), ink, &surfaces, 4.5),
            ),
            ("border-inactive", mix(main, ink, 0.3)),
            ("shadow", mix(Color32::BLACK, dominant, 0.07)),
        ] {
            p.colors.insert(k.to_owned(), c);
        }
    }
    // Same ordering as the ordinary theme: explicit individual customisations win.
    for (k, c) in css.iter().chain(script.iter()) {
        p.colors.insert(k.clone(), *c);
    }
    p
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contrast_on_mono_pastel_and_saturated_covers() {
        let none = BTreeMap::new();
        for r in (0..=255).step_by(51) {
            for g in (0..=255).step_by(51) {
                for b in (0..=255).step_by(51) {
                    let p = resolve(
                        Some([
                            Color32::from_rgb(r, g, b),
                            Color32::from_rgb(b, r, g),
                            Color32::from_rgb(g, b, r),
                        ]),
                        &none,
                        &none,
                    );
                    for k in [
                        "main",
                        "sidebar",
                        "card",
                        "main-elevated",
                        "highlight",
                        "highlight-elevated",
                    ] {
                        for (fg, t) in [
                            ("text", 7.),
                            ("subtext", 4.5),
                            ("accent", 4.5),
                            ("button-active", 4.5),
                        ] {
                            assert!(ratio(p.get(fg), p.get(k)) >= t, "{r},{g},{b}: {fg}/{k}");
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn user_css_and_scripts_have_existing_precedence() {
        let css = BTreeMap::from([
            ("accent".into(), Color32::RED),
            ("card".into(), Color32::GREEN),
        ]);
        let js = BTreeMap::from([("accent".into(), Color32::BLUE)]);
        for sample in [None, Some([Color32::WHITE; 3])] {
            let p = resolve(sample, &css, &js);
            assert_eq!(p.get("accent"), Color32::BLUE);
            assert_eq!(p.get("card"), Color32::GREEN);
        }
    }
    #[test]
    fn no_cover_uses_stable_neutral_fallback() {
        let n = BTreeMap::new();
        assert_eq!(resolve(None, &n, &n).colors, THEMES[0].palette().colors);
    }
}
