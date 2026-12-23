//! Native Rust adaptations. Rights and explicit fidelity differences: themes/external/README.md.
use super::{BuiltinTheme, Mood, Shape};
pub const WINAMP: &str = "Winamp Classic";
pub const PIONEER: &str = "PioneerVFD";
pub const AERO: &str = "Frutiger Aero (Classic)";
pub const AEROTEAL: &str = "Frutiger Aero (Teal)";
pub const AEROBLISS: &str = "Frutiger Aero (Bliss)";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Amp,
    Vfd,
    Aqua,
    Teal,
    Bliss,
}
impl Skin {
    pub fn aero(self) -> bool {
        matches!(self, Self::Aqua | Self::Teal | Self::Bliss)
    }
}
pub fn skin(name: &str) -> Option<Skin> {
    Some(match name {
        WINAMP => Skin::Amp,
        PIONEER => Skin::Vfd,
        AERO => Skin::Aqua,
        AEROTEAL => Skin::Teal,
        AEROBLISS => Skin::Bliss,
        _ => return None,
    })
}
pub const THEMES: &[BuiltinTheme] = &[
    BuiltinTheme {
        name: WINAMP,
        mood: Mood::Dark,
        origin: "Winamp Classic by afonsoamaro (native port)",
        font: Some("Consolas"),
        colors: &[
            ("text", "#00ff00"),
            ("subtext", "#00b800"),
            ("main", "#000000"),
            ("sidebar", "#2b2b38"),
            ("main-elevated", "#1a1a22"),
            ("highlight", "#0000c6"),
            ("highlight-elevated", "#262674"),
            ("card", "#1a1a22"),
            ("button", "#3c3c4c"),
            ("button-active", "#00ff00"),
            ("accent", "#79f552"),
            ("accent-active", "#f3ba3b"),
            ("notification", "#303080"),
            ("notification-error", "#c60000"),
            ("border-inactive", "#575765"),
            ("shadow", "#000000"),
        ],
    },
    BuiltinTheme {
        name: PIONEER,
        mood: Mood::Dark,
        origin: "PioneerVFD by adainstarks (native port)",
        font: Some("Consolas"),
        colors: &[
            ("text", "#3ce0ee"),
            ("subtext", "#06b2c5"),
            ("main", "#02060c"),
            ("sidebar", "#151f29"),
            ("main-elevated", "#101f2a"),
            ("highlight", "#183341"),
            ("highlight-elevated", "#1a3a5c"),
            ("card", "#06121e"),
            ("button", "#079eaf"),
            ("button-active", "#00ffff"),
            ("accent", "#03c9dc"),
            ("accent-active", "#79fbfc"),
            ("notification", "#079eaf"),
            ("notification-error", "#ff6464"),
            ("border-inactive", "#46515b"),
            ("shadow", "#000000"),
        ],
    },
    BuiltinTheme {
        name: AERO,
        mood: Mood::Light,
        origin: "Frutiger Aero (Classic) by SrPictus (native port)",
        font: Some("Tahoma"),
        colors: &[
            ("text", "#000000"),
            ("subtext", "#3c3c3c"),
            ("main", "#c0c0c0"),
            ("sidebar", "#ffffff"),
            ("main-elevated", "#c0c0c0"),
            ("highlight", "#dfdfdf"),
            ("highlight-elevated", "#d4d4d4"),
            ("card", "#c0c0c0"),
            ("button", "#000080"),
            ("button-active", "#1084d0"),
            ("accent", "#00437c"),
            ("accent-active", "#075586"),
            ("notification", "#000080"),
            ("notification-error", "#c00000"),
            ("border-inactive", "#808080"),
            ("shadow", "#000000"),
        ],
    },
    BuiltinTheme {
        name: AEROTEAL,
        mood: Mood::Light,
        origin: "Frutiger Aero (Teal) by SrPictus (native port)",
        font: Some("Tahoma"),
        colors: &[
            ("text", "#000000"),
            ("subtext", "#3c3c3c"),
            ("main", "#c0c0c0"),
            ("sidebar", "#ffffff"),
            ("main-elevated", "#c0c0c0"),
            ("highlight", "#dfdfdf"),
            ("highlight-elevated", "#d4d4d4"),
            ("card", "#c0c0c0"),
            ("button", "#008080"),
            ("button-active", "#10b0b0"),
            ("accent", "#006868"),
            ("accent-active", "#063c3c"),
            ("notification", "#008080"),
            ("notification-error", "#c00000"),
            ("border-inactive", "#808080"),
            ("shadow", "#000000"),
        ],
    },
    BuiltinTheme {
        name: AEROBLISS,
        mood: Mood::Light,
        origin: "Frutiger Aero (Bliss) by SrPictus (native port)",
        font: Some("Tahoma"),
        colors: &[
            ("text", "#000000"),
            ("subtext", "#3c3c3c"),
            ("main", "#c0c0c0"),
            ("sidebar", "#ffffff"),
            ("main-elevated", "#c0c0c0"),
            ("highlight", "#dfdfdf"),
            ("highlight-elevated", "#d4d4d4"),
            ("card", "#c0c0c0"),
            ("button", "#0a246a"),
            ("button-active", "#3a6ea5"),
            ("accent", "#0a246a"),
            ("accent-active", "#244f8e"),
            ("notification", "#0a246a"),
            ("notification-error", "#c00000"),
            ("border-inactive", "#808080"),
            ("shadow", "#000000"),
        ],
    },
];
pub fn shape(name: &str) -> Option<Shape> {
    Some(match skin(name)? {
        Skin::Amp => Shape {
            zoom: 0.97,
            radius: 0,
            gap: 5.,
            row: 44.,
        },
        Skin::Vfd => Shape {
            zoom: 0.98,
            radius: 1,
            gap: 5.,
            row: 48.,
        },
        _ => Shape {
            zoom: 1.,
            radius: 0,
            gap: 10.,
            row: 50.,
        },
    })
}
pub fn credit(name: &str) -> Option<(&'static str, &'static str)> {
    Some(match skin(name)? {
        Skin::Amp => (
            "afonsoamaro",
            "https://github.com/afonsoamaro/spicetify-winamp-classic/tree/fb95ec5dbbe2b7eaaeaf051dc437d1ecacad94bd",
        ),
        Skin::Vfd => (
            "adainstarks",
            "https://github.com/adainstarks/PioneerVFD/tree/5f738353d8a54716cdc87d70e423ffa8e1bedbbd",
        ),
        _ => (
            "SrPictus",
            "https://github.com/SrPictus/Pic-studio/tree/7fc733b8b281304dd9f8e6fd984810c1c8d0c976/themes/frutiger-aero",
        ),
    })
}
pub fn match_listing(repo: &str, title: &str) -> Option<&'static str> {
    if repo.eq_ignore_ascii_case("afonsoamaro/spicetify-winamp-classic")
        && title.eq_ignore_ascii_case("Winamp Classic")
    {
        Some(WINAMP)
    } else if repo.eq_ignore_ascii_case("adainstarks/PioneerVFD")
        && title.eq_ignore_ascii_case("PioneerVFD")
    {
        Some(PIONEER)
    } else if repo.eq_ignore_ascii_case("SrPictus/Pic-studio")
        && title.eq_ignore_ascii_case("Frutiger Aero")
    {
        Some(AERO)
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn external_sources_are_pinned_and_same_name_is_not_enough() {
        for b in THEMES {
            assert!(shape(b.name).is_some());
            assert!(credit(b.name).unwrap().1.contains("/tree/"));
        }
        assert_eq!(
            match_listing("aoi1231/spicetify-theme-frutigeraero", "Frutiger Aero"),
            None
        );
        assert_eq!(match_listing("SrPictus/Pic-studio", "Scene"), None);
        assert_eq!(
            match_listing("SrPictus/Pic-studio", "Frutiger Aero"),
            Some(AERO)
        );
    }
}
