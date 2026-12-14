//! Colourful themes. Colours follow the Spicetify themes named in each origin; see NOTICE.

use super::{BuiltinTheme, Mood};

pub const THEMES: &[BuiltinTheme] = &[
    BuiltinTheme {
        name: "Onepunch Sunset",
        mood: Mood::Colourful,
        origin: "Onepunch, dark scheme",
        colors: &[
            // Gruvbox's warm paper text on near-black, with the scheme's green as the one loud colour.
            ("text", "#d5c4a1"),
            ("subtext", "#a89984"),
            ("main", "#1d2021"),
            ("sidebar", "#161819"),
            ("main-elevated", "#32302f"),
            ("highlight", "#3c3836"),
            ("highlight-elevated", "#453f3c"),
            ("card", "#32302f"),
            ("button", "#8ec07c"),
            ("button-active", "#a9d59a"),
            ("accent", "#8ec07c"),
            ("accent-active", "#b8e0a8"),
            // The scheme's red, deepened so the notice text stays readable on it.
            ("notification", "#c0361f"),
            ("notification-error", "#fb4934"),
            ("border-inactive", "#504945"),
            ("shadow", "#000000"),
        ],
        font: None,
    },
    BuiltinTheme {
        name: "Ziro Violet",
        mood: Mood::Colourful,
        origin: "Ziro, purple-dark scheme",
        colors: &[
            // Pale lilac on charcoal; the pale tone is both text and the accent, as in Ziro.
            ("text", "#d8c4f1"),
            ("subtext", "#a293b8"),
            ("main", "#221f26"),
            ("sidebar", "#17151b"),
            ("main-elevated", "#302b36"),
            ("highlight", "#2b2732"),
            ("highlight-elevated", "#38333f"),
            ("card", "#1a181e"),
            ("button", "#d8c4f1"),
            ("button-active", "#e4d6f8"),
            ("accent", "#d8c4f1"),
            ("accent-active", "#c9aef0"),
            ("notification", "#6a5a86"),
            ("notification-error", "#fb7c7c"),
            ("border-inactive", "#3b3546"),
            ("shadow", "#121016"),
        ],
        font: None,
    },
    BuiltinTheme {
        name: "Cotton Candy",
        mood: Mood::Colourful,
        origin: "StarryNight, Cotton-candy scheme",
        colors: &[
            // Black panels with the scheme's lilac cards and blue/pink sky around them.
            ("text", "#ffffff"),
            ("subtext", "#d6c2e0"),
            ("main", "#000000"),
            ("sidebar", "#2a1a33"),
            ("main-elevated", "#7a2f89"),
            ("highlight", "#5c2370"),
            ("highlight-elevated", "#8c379c"),
            ("card", "#9f45b0"),
            ("button", "#d3e9ff"),
            ("button-active", "#ff9ecb"),
            ("accent", "#ff71b2"),
            ("accent-active", "#ff9ecb"),
            ("notification", "#4687d6"),
            ("notification-error", "#e22134"),
            ("border-inactive", "#4a2f56"),
            ("shadow", "#000000"),
        ],
        font: None,
    },
];
