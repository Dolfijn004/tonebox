//! Tonebox's own themes.
//!
//! Each theme keeps the mood and the colours of a well-known Spicetify theme, rebuilt on the
//! colours Tonebox paints with (`--spice-*`, see AGENTS.md). The original eleven profiles are palette interpretations:
//! only the palette, with Tonebox's own names for the surfaces. The origin of every palette is in
//! the NOTICE file next to the source. The separate Marketplace ports also ship pinned upstream
//! CSS and licensing as inert source references; egui never executes that CSS or theme.js.
//!
//! A theme is a list of Spicetify colour names and hex values. `Palette` fills in every other
//! name with Spicetify's default, the same way a Spicetify colour scheme does.

use eframe::egui::Color32;

use crate::spicetify::Palette;
pub use crate::spicetify::parse_hex;

pub mod expressive;
pub mod colorful;
pub mod drastic;
pub mod dark;
pub mod light;
pub mod marketplace;
pub mod extras_visual;
pub mod external;
pub mod album_dynamic;
pub mod catalog;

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

/// The shape a theme gives the window, next to its colours.
///
/// Spicetify themes change more than colour: some float their panels apart, some are dense and
/// square, some are airy and round. Tonebox's window has one layout, so the shape is the number the
/// layout really reads: how large the whole window is drawn.
#[derive(Clone, Copy)]
pub struct Shape {
    /// Scale of the whole window (like the zoom a person can set in custom.css).
    pub zoom: f32,
    /// Rounding of panels and cards. Square themes stay near 0, airy themes near 20.
    pub radius: u8,
    /// Space between the panels, in points. Floating themes push the panels apart.
    pub gap: f32,
    /// Height of one track row, in points. Dense themes show more rows.
    pub row: f32,
}

impl Default for Shape {
    fn default() -> Self {
        Shape { zoom: 1.0, radius: 8, gap: 8.0, row: 56.0 }
    }
}

/// What each theme does to the shape of the window.
pub fn shape(name: &str) -> Shape {
    if let Some(sh)=external::shape(name).or_else(||extras_visual::shape(name)){return sh;}
    if name==album_dynamic::NAME {return Shape{zoom:1.03,radius:16,gap:12.0,row:58.0};}
    if let Some(s)=expressive::shape(name){return s}
    match name {
        // Dribbblish floats its panels and breathes: a little larger than the default.
        "Dribbblish Lime" => Shape { zoom: 1.06, radius: 16, gap: 14.0, row: 60.0 },
        // Nightlight is tight and dark, a little smaller.
        "Nightlight" => Shape { zoom: 0.98, radius: 10, gap: 8.0, row: 54.0 },
        // Dreary is a blocky, compact player with almost square panels.
        "Dreary Golden" => Shape { zoom: 0.94, radius: 4, gap: 6.0, row: 52.0 },
        // Sleek shows more rows at once: the densest, squarest of the eleven.
        "Vanta Black" => Shape { zoom: 0.90, radius: 2, gap: 4.0, row: 46.0 },
        // StarryNight gives the sky room.
        "Starry Night" => Shape { zoom: 1.03, radius: 18, gap: 12.0, row: 58.0 },
        // Onepunch is a compact, paper-tight list.
        "Onepunch Paper" => Shape { zoom: 0.96, radius: 6, gap: 6.0, row: 50.0 },
        // Flow is light and roomy.
        "Flow Silver" => Shape { zoom: 1.05, radius: 14, gap: 12.0, row: 58.0 },
        // Matte is flat and rectangular, close to the default.
        "Matte Porcelain" => Shape { zoom: 1.0, radius: 3, gap: 8.0, row: 56.0 },
        // Onepunch's dark scheme is as tight as its light one.
        "Onepunch Sunset" => Shape { zoom: 0.95, radius: 6, gap: 6.0, row: 50.0 },
        // Ziro is the airiest: floating round cards, big rows.
        "Ziro Violet" => Shape { zoom: 1.09, radius: 20, gap: 16.0, row: 62.0 },
        // Cotton Candy sits between the two.
        "Cotton Candy" => Shape { zoom: 1.02, radius: 12, gap: 10.0, row: 56.0 },
        marketplace::STARRY => Shape { zoom: 1.0, radius: 8, gap: 8.0, row: 56.0 },
        marketplace::SIENNA => Shape { zoom: 1.0, radius: 4, gap: 6.0, row: 56.0 },
        _ => Shape::default(),
    }
}

/// Every theme that ships with Tonebox, dark first, then light, then colourful.
pub fn all() -> Vec<&'static BuiltinTheme> {
    let mut out: Vec<&'static BuiltinTheme> = Vec::new();
    for list in [dark::THEMES, light::THEMES, colorful::THEMES, marketplace::THEMES, expressive::THEMES, external::THEMES, extras_visual::THEMES, album_dynamic::THEMES] {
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

#[cfg(test)]
mod check;
