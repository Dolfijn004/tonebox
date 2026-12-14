//! Light themes. The colours follow the Spicetify schemes named in each `origin`; see NOTICE.
//! Tonebox paints its panels with `main`, the frame around them with `sidebar`, and raised
//! surfaces (fields, menus, chips) with `main-elevated`.

use super::{BuiltinTheme, Mood};

pub const THEMES: &[BuiltinTheme] = &[
    // Gruvbox paper, green buttons, a red mark for the playing song.
    BuiltinTheme {
        name: "Onepunch Paper",
        mood: Mood::Light,
        origin: "Onepunch, light scheme",
        colors: &[
            ("text", "#504945"),
            ("subtext", "#79740e"),
            ("main", "#f9f5d7"),
            ("sidebar", "#f2e5bc"),
            ("main-elevated", "#fffdf2"),
            ("highlight", "#efe6c8"),
            ("highlight-elevated", "#e8d9b0"),
            ("card", "#f2e5bc"),
            ("button", "#427b58"),
            ("button-active", "#4b8c64"),
            ("accent", "#9d0006"),
            ("accent-active", "#b71c0c"),
            ("notification", "#9d0006"),
            ("notification-error", "#cc2418"),
            ("border-inactive", "#dbd6bd"),
            ("shadow", "#d5c4a1"),
        ],
        font: None,
    },
    // A cool grey page with white frame and cards: the calmest of the three.
    BuiltinTheme {
        name: "Flow Silver",
        mood: Mood::Light,
        origin: "Flow, Silver scheme",
        colors: &[
            // Steel blue instead of the scheme's grey link: grey reads too faint as accent text.
            ("text", "#434446"),
            ("subtext", "#5a5f62"),
            ("main", "#d3d8db"),
            ("sidebar", "#ffffff"),
            ("main-elevated", "#e8ecee"),
            ("highlight", "#dfe3e6"),
            ("highlight-elevated", "#eef1f3"),
            ("card", "#e8ede6"),
            ("button", "#3f4447"),
            ("button-active", "#545a5e"),
            ("accent", "#33586f"),
            ("accent-active", "#24455c"),
            ("notification", "#33586f"),
            ("notification-error", "#d93b3b"),
            ("border-inactive", "#b9bdc0"),
            ("shadow", "#b7bbbd"),
        ],
        font: None,
    },
    // Porcelain white and blue: the closest to a clean office look.
    BuiltinTheme {
        name: "Matte Porcelain",
        mood: Mood::Light,
        origin: "Matte, porcelain scheme",
        colors: &[
            ("text", "#3f4b56"),
            ("subtext", "#70828f"),
            ("main", "#f9f9fb"),
            ("sidebar", "#dfe1e8"),
            ("main-elevated", "#eef0f6"),
            ("highlight", "#f0f1f6"),
            ("highlight-elevated", "#e3e6ea"),
            ("card", "#e3e6ea"),
            // The scheme's link blue (#43a8ff) is too light for the playing song's text.
            ("button", "#43a8ff"),
            ("button-active", "#038aff"),
            ("accent", "#1a6fb5"),
            ("accent-active", "#14538a"),
            ("notification", "#3f4b56"),
            ("notification-error", "#e6395f"),
            ("border-inactive", "#d8dadd"),
            ("shadow", "#6d6e71"),
        ],
        font: None,
    },
];
