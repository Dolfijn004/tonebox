//! Checks on the themes that ship with Tonebox: every colour is there, the picker can find each
//! theme by the name it saves, the palette reaches the window unchanged, and the text stays
//! readable. A missing colour would show as magenta instead of failing loudly, so the tests look
//! for it by name.

use super::*;

/// One sRGB channel as WCAG asks for it.
fn channel(c: u8) -> f64 {
    let v = c as f64 / 255.0;
    if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn luminance(c: eframe::egui::Color32) -> f64 {
    0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
}

/// Contrast ratio between two colours, from 1.0 (the same) to 21.0 (black on white).
fn contrast(a: eframe::egui::Color32, b: eframe::egui::Color32) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[test]
fn every_theme_sets_every_colour_the_window_paints() {
    for t in all() {
        for key in REQUIRED {
            let hits: Vec<&str> = t.colors.iter().filter(|(k, _)| k == key).map(|(_, v)| *v).collect();
            assert_eq!(hits.len(), 1, "{} sets \"{}\" {} times", t.name, key, hits.len());
            let v = hits[0];
            assert!(
                v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
                "{}: \"{}\" is {v}, not a lowercase #rrggbb",
                t.name,
                key
            );
            assert!(parse_hex(v).is_some(), "{}: \"{}\" value {v} does not parse", t.name, key);
        }
        let unknown: Vec<&str> = t.colors.iter().map(|(k, _)| *k).filter(|k| !REQUIRED.contains(k)).collect();
        assert!(unknown.is_empty(), "{} sets colours Tonebox never reads: {unknown:?}", t.name);
    }
}

#[test]
fn the_picker_retains_the_original_eleven_and_every_reviewed_port() {
    let themes = all();
    assert_eq!(themes.len(), 11 + marketplace::THEMES.len() + expressive::THEMES.len() + external::THEMES.len() + extras_visual::THEMES.len() + album_dynamic::THEMES.len());
    for (i, t) in themes.iter().enumerate() {
        assert!(themes.iter().skip(i + 1).all(|o| o.name != t.name), "two themes are called {}", t.name);
        assert!(!t.origin.is_empty(), "{} has no origin line", t.name);
    }
    for mood in [Mood::Dark, Mood::Light, Mood::Colourful] {
        let n = of_mood(mood).len();
        assert!(n >= 2, "only {n} {} themes; the picker needs at least two per mood", mood.label());
    }
}

#[test]
fn a_saved_choice_finds_its_theme_again() {
    for t in all() {
        let found = find(t.name).unwrap_or_else(|| panic!("settings.json cannot resolve \"{}\"", t.name));
        assert!(std::ptr::eq(found, t), "find(\"{}\") returned another theme", t.name);
    }
    assert!(find("no such theme").is_none());
    assert!(find("").is_none());
}

#[test]
fn the_window_gets_the_theme_colours() {
    for t in all() {
        let pal = t.palette();
        for key in REQUIRED {
            let want = t.color(key);
            assert_eq!(pal.get(key), want, "{}: the palette does not carry \"{}\"", t.name, key);
            assert_ne!(want, eframe::egui::Color32::from_rgb(255, 0, 255), "{}: \"{}\" is missing", t.name, key);
        }
    }
}

#[test]
fn text_stays_readable_on_every_theme() {
    for t in all() {
        for surface in ["main", "sidebar", "main-elevated"] {
            let r = contrast(t.color("text"), t.color(surface));
            assert!(r >= 4.5, "{}: text on {surface} is {r:.2}:1, below 4.5", t.name);
        }
        let sub = contrast(t.color("subtext"), t.color("main"));
        assert!(sub >= 3.0, "{}: subtext on main is {sub:.2}:1, below 3.0", t.name);
        let text = contrast(t.color("text"), t.color("main"));
        assert!(sub < text, "{}: subtext ({sub:.2}:1) is not dimmer than text ({text:.2}:1)", t.name);
    }
}

#[test]
fn header_text_stays_readable_on_every_theme() {
    for t in all() {
        let main = t.color("main");
        let text = t.color("text");
        let sub = t.color("subtext");
        let accent = t.color("accent");
        // Pages tint the header with the accent, home mixes it with the window, and the glow from a
        // cover can be any colour. Every case has to stay readable.
        let bases = [accent, crate::ui_kit::mix(accent, main, 0.45), eframe::egui::Color32::WHITE, eframe::egui::Color32::BLACK, eframe::egui::Color32::from_rgb(255, 0, 255)];
        for base in bases {
            let top = crate::ui_kit::header_top(base, main, text, sub);
            let tr = contrast(text, top);
            let sr = contrast(sub, top);
            assert!(tr >= 4.5, "{}: header text on {base:?} is {tr:.2}:1, below 4.5", t.name);
            assert!(sr >= 3.0, "{}: header subtext on {base:?} is {sr:.2}:1, below 3.0", t.name);
        }
    }
}

#[test]
fn every_theme_has_its_own_shape() {
    for t in all() {
        let sh = shape(t.name);
        assert!(
            (marketplace::credit(t.name).is_some() || expressive::kind(t.name).is_some() || t.name=="mcloud") || sh.zoom != 1.0 || sh.radius != 8 || sh.gap != 8.0 || sh.row != 56.0,
            "{} has no shape entry",
            t.name
        );
    }
}
