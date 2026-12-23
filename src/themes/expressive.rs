//! Native profiles for three separately attributed designs. Schemes are data, never executed.
use super::{BuiltinTheme, Mood, Shape};
use crate::spicetify::Palette;
use eframe::egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ziro,
    Text,
    Terminal,
}

pub fn kind(name: &str) -> Option<Kind> {
    match name.strip_prefix("Marketplace: ").unwrap_or(name) {
        "Ziro" => Some(Kind::Ziro),
        "text" | "text (Terminal)" => Some(Kind::Text),
        "Terminal" | "Terminal (jesuisban22-code)" => Some(Kind::Terminal),
        _ => None,
    }
}
pub fn shape(name: &str) -> Option<Shape> {
    Some(match kind(name)? {
        Kind::Ziro => Shape {
            zoom: 1.,
            radius: 10,
            gap: 4.,
            row: 56.,
        },
        Kind::Text => Shape {
            zoom: 1.,
            radius: 0,
            gap: 16.,
            row: 46.,
        },
        Kind::Terminal => Shape {
            zoom: 1.,
            radius: 2,
            gap: 8.,
            row: 48.,
        },
    })
}
pub fn credit(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind(name)? {
        Kind::Ziro => (
            "schnensch0",
            "https://github.com/spicetify/spicetify-themes/tree/78a2b38413c2b4fb64b44ffeab2bc41b04dd11ce/Ziro",
        ),
        Kind::Text => (
            "darkthemer",
            "https://github.com/spicetify/spicetify-themes/tree/78a2b38413c2b4fb64b44ffeab2bc41b04dd11ce/text",
        ),
        Kind::Terminal => (
            "jesuisban22-code",
            "https://github.com/jesuisban22-code/spicetify-terminal/tree/da7cfec1e9f598e096549fea5ef7f772476ebf8c",
        ),
    })
}
pub fn surface(name: &str, role: &str, pal: &Palette) -> Option<Color32> {
    Some(match (kind(name)?, role) {
        (Kind::Terminal, "library" | "bar") => pal.get("sidebar"),
        (_, "library" | "bar" | "main" | "side" | "nav") => pal.get("main"),
        _ => return None,
    })
}

pub static THEMES: &[BuiltinTheme] = &[
    BuiltinTheme {
        name: "Ziro",
        mood: Mood::Dark,
        origin: "Ziro · schnensch0 · Blue Dark",
        colors: ZIRO,
        font: None,
    },
    BuiltinTheme {
        name: "text (Terminal)",
        mood: Mood::Dark,
        origin: "text · darkthemer · Spotify",
        colors: TEXT,
        font: Some("Consolas"),
    },
    BuiltinTheme {
        name: "Terminal",
        mood: Mood::Dark,
        origin: "Terminal · jesuisban22-code · Kali-Dark",
        colors: TERMINAL,
        font: Some("Consolas"),
    },
];

macro_rules! palette {
    ($t:literal,$s:literal,$m:literal,$side:literal,$e:literal,$h:literal,$he:literal,$c:literal,$a:literal,$aa:literal,$n:literal,$err:literal,$b:literal,$sh:literal) => {
        &[
            ("text", $t),
            ("subtext", $s),
            ("main", $m),
            ("sidebar", $side),
            ("main-elevated", $e),
            ("highlight", $h),
            ("highlight-elevated", $he),
            ("card", $c),
            ("button", $a),
            ("button-active", $aa),
            ("accent", $a),
            ("accent-active", $aa),
            ("notification", $n),
            ("notification-error", $err),
            ("border-inactive", $b),
            ("shadow", $sh),
        ]
    };
}
const ZIRO: &[(&str, &str)] = palette!(
    "#bde6fb", "#6d8692", "#1e2529", "#1e2529", "#1e2529", "#2a3439", "#171d20", "#171d20",
    "#bde6fb", "#bde6fb", "#171d20", "#fb7c7c", "#2a3439", "#171d20"
);
const TEXT: &[(&str, &str)] = palette!(
    "#ffffff", "#b3b3b3", "#121212", "#121212", "#121212", "#1a1a1a", "#1a1a1a", "#121212",
    "#1db954", "#1ed760", "#4687d6", "#e22134", "#535353", "#000000"
);
const TERMINAL: &[(&str, &str)] = palette!(
    "#e6e6e6", "#8a93a6", "#15171c", "#121317", "#1b1e25", "#1f2229", "#262a33", "#1b1e25",
    "#5ebdab", "#7fd4c4", "#2777ff", "#d41919", "#3a3d46", "#000000"
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinct_provenance_and_aliases() {
        assert_eq!(kind("Marketplace: text"), Some(Kind::Text));
        assert_eq!(kind("Ziro Violet"), None);
        assert_ne!(credit("text"), credit("Terminal"));
        assert_ne!(shape("Terminal").unwrap().gap, shape("text").unwrap().gap);
        for b in THEMES {
            assert!(credit(b.name).is_some());
            assert!(kind(b.name).is_some());
        }
    }
}
