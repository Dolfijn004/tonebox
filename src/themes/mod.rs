//! Tonebox's own themes.
//!
//! Each theme keeps the mood and the colours of a well-known Spicetify theme, rebuilt on the
//! colours Tonebox paints with (`--spice-*`, see AGENTS.md). No CSS from those themes is copied:
//! only the palette, with Tonebox's own names for the surfaces. The origin of every palette is in
//! the NOTICE file next to the source.
//!
//! A theme is a list of Spicetify colour names and hex values. `Palette` fills in every other
//! name with Spicetify's default, the same way a Spicetify colour scheme does.

use eframe::egui::Color32;

use crate::spicetify::Palette;

pub mod colorful;
pub mod dark;
pub mod light;

/// Where a theme sits in the picker. The order here is the order the picker draws them in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mood {
    Dark,
    Light,
    Colourful,
}

impl Mood {
    pub fn label(self) -> &'static str {
        match self {
            Mood::Dark => "Dark",
            Mood::Light => "Light",
            Mood::Colourful => "Colourful",
        }
    }
}

/// One theme that ships with Tonebox.
pub struct BuiltinTheme {
    /// Shown in the picker and saved in settings.json.
    pub name: &'static str,
    pub mood: Mood,
    /// Where the colours come from, in plain words ("Dribbblish, dark scheme").
    pub origin: &'static str,
    /// Spicetify colour name (without `--spice-`) and its value as `#rrggbb`.
    pub colors: &'static [(&'static str, &'static str)],
    /// The font the theme asks for, when it has one. Tonebox falls back to Segoe UI.
    pub font: Option<&'static str>,
}

impl BuiltinTheme {
    /// One colour of this theme, or magenta when the theme forgot it (a bug, not a look).
    pub fn color(&self, key: &str) -> Color32 {
        self.colors
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| parse_hex(v))
            .unwrap_or(Color32::from_rgb(255, 0, 255))
    }

    /// The full palette: Spicetify's defaults with this theme's colours over them.
    pub fn palette(&self) -> Palette {
        let mut p = Palette::default_dark();
        for (k, v) in self.colors {
            if let Some(c) = parse_hex(v) {
                p.colors.insert((*k).to_string(), c);
            }
        }
        p
    }
}

/// Every theme that ships with Tonebox, dark first, then light, then colourful.
pub fn all() -> Vec<&'static BuiltinTheme> {
    let mut out: Vec<&'static BuiltinTheme> = Vec::new();
    for list in [dark::THEMES, light::THEMES, colorful::THEMES] {
        out.extend(list.iter());
    }
    out
}

/// The themes of one mood, in the order they were written.
pub fn of_mood(mood: Mood) -> Vec<&'static BuiltinTheme> {
    all().into_iter().filter(|t| t.mood == mood).collect()
}

pub fn find(name: &str) -> Option<&'static BuiltinTheme> {
    all().into_iter().find(|t| t.name == name)
}

/// The colours every built-in theme must set: the ones Tonebox paints its window with.
#[cfg(test)]
pub const REQUIRED: &[&str] = &[
    "text",
    "subtext",
    "main",
    "sidebar",
    "main-elevated",
    "highlight",
    "highlight-elevated",
    "card",
    "button",
    "button-active",
    "accent",
    "accent-active",
    "notification",
    "notification-error",
    "border-inactive",
    "shadow",
];

/// `#rgb`, `#rrggbb` and `#rrggbbaa`, the forms Spicetify's color.ini uses.
pub fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    match s.len() {
        6 => Some(Color32::from_rgb(byte(0)?, byte(2)?, byte(4)?)),
        8 => Some(Color32::from_rgba_unmultiplied(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
        3 => {
            let d = |i: usize| u8::from_str_radix(&s[i..i + 1].repeat(2), 16).ok();
            Some(Color32::from_rgb(d(0)?, d(1)?, d(2)?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod check;
