//! Native translations of three pinned Marketplace releases. Source notices in themes/extras_visual/.
use super::{BuiltinTheme, Mood, Shape};

pub const RHYTHIA: &str = "Rhythia";
pub const MIRAGE: &str = "Mirage";
pub const RETROGRADE: &str = "Retrograde";
pub static THEMES: &[BuiltinTheme] = &[
    BuiltinTheme {
        name: RHYTHIA,
        mood: Mood::Colourful,
        origin: "Rhythm game song wheel and topographic playfield",
        font: None,
        colors: &[
            ("text", "#ffffff"),
            ("subtext", "#b9b4c7"),
            ("main", "#16131d"),
            ("sidebar", "#120f18"),
            ("main-elevated", "#1f1b28"),
            ("highlight", "#2a2635"),
            ("highlight-elevated", "#2f2a3b"),
            ("card", "#221e2c"),
            ("button", "#d9a925"),
            ("button-active", "#e6b83a"),
            ("accent", "#d9a925"),
            ("accent-active", "#e6b83a"),
            ("notification", "#3a3d4f"),
            ("notification-error", "#c0392b"),
            ("border-inactive", "#686274"),
            ("shadow", "#07060a"),
        ],
    },
    BuiltinTheme {
        name: MIRAGE,
        mood: Mood::Dark,
        origin: "Album-coloured glass and immersive lyric stage",
        font: None,
        colors: &[
            ("text", "#f5f3ff"),
            ("subtext", "#b9b4cc"),
            ("main", "#07060c"),
            ("sidebar", "#0b0a12"),
            ("main-elevated", "#12101c"),
            ("highlight", "#1c1929"),
            ("highlight-elevated", "#262236"),
            ("card", "#14121e"),
            ("button", "#b69cff"),
            ("button-active", "#d4c6ff"),
            ("accent", "#b69cff"),
            ("accent-active", "#d4c6ff"),
            ("notification", "#7c5cff"),
            ("notification-error", "#ff5c7a"),
            ("border-inactive", "#514966"),
            ("shadow", "#000000"),
        ],
    },
    BuiltinTheme {
        name: RETROGRADE,
        mood: Mood::Dark,
        origin: "Classic desktop player with graphite panels and silvery table chrome",
        font: None,
        colors: &[
            ("text", "#eeeeee"),
            ("subtext", "#c2c2c2"),
            ("main", "#303030"),
            ("sidebar", "#414141"),
            ("main-elevated", "#383838"),
            ("highlight", "#4b4b4b"),
            ("highlight-elevated", "#555555"),
            ("card", "#383838"),
            ("button", "#a4cc35"),
            ("button-active", "#b4db46"),
            ("accent", "#a4cc35"),
            ("accent-active", "#b4db46"),
            ("notification", "#a4cc35"),
            ("notification-error", "#e77968"),
            ("border-inactive", "#646464"),
            ("shadow", "#161616"),
        ],
    },
];

pub fn shape(name: &str) -> Option<Shape> {
    let (zoom, radius, gap, row) = match name {
        RHYTHIA => (1.0, 12, 10., 52.),
        MIRAGE => (1.0, 20, 12., 58.),
        RETROGRADE => (0.98, 2, 3., 43.),
        _ => return None,
    };
    Some(Shape {
        zoom,
        radius,
        gap,
        row,
    })
}

pub fn credit(name: &str) -> Option<(&'static str, &'static str)> {
    match name {
        RHYTHIA => Some((
            "nukedrust-pixel",
            "https://github.com/nukedrust-pixel/Rhythia/tree/b8b985f713e18937cb4bf373db22b22c8958bfdc",
        )),
        MIRAGE => Some((
            "Passimoritz",
            "https://github.com/Passimoritz/spicetify-mirage/tree/3ee72ff50ad66655af19445e3e95ae18b908acc6",
        )),
        RETROGRADE => Some((
            "skeptical08 · Retrograde contributors",
            "https://github.com/skeptical08/Retrograde/tree/fded0aa0703843cb644287b8cb5d8ed82afa75d3",
        )),
        _ => None,
    }
}

/// Both coordinates are required: unrelated Marketplace listings can have the same title.
pub fn match_listing(repo: &str, title: &str) -> Option<&'static str> {
    if repo.eq_ignore_ascii_case("nukedrust-pixel/Rhythia") && title.eq_ignore_ascii_case(RHYTHIA) {
        return Some(RHYTHIA);
    }
    if repo.eq_ignore_ascii_case("Passimoritz/spicetify-mirage")
        && title.eq_ignore_ascii_case(MIRAGE)
    {
        return Some(MIRAGE);
    }
    if repo.eq_ignore_ascii_case("skeptical08/Retrograde") && title.eq_ignore_ascii_case(RETROGRADE)
    {
        return Some(RETROGRADE);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_identity_and_license() {
        for t in THEMES {
            let (_, url) = credit(t.name).unwrap();
            let (repo, rev) = url
                .strip_prefix("https://github.com/")
                .unwrap()
                .split_once("/tree/")
                .unwrap();
            assert_eq!(rev.len(), 40);
            assert_eq!(match_listing(repo, t.name), Some(t.name));
            assert_eq!(match_listing("another/author", t.name), None);
            for k in super::super::REQUIRED {
                assert!(t.colors.iter().any(|(s, _)| s == k));
            }
        }
        for license in [
            include_str!("../../themes/extras_visual/Rhythia/LICENSE"),
            include_str!("../../themes/extras_visual/Mirage/LICENSE"),
            include_str!("../../themes/extras_visual/Retrograde/LICENSE"),
        ] {
            assert!(
                license.contains("MIT License") && license.contains("Permission is hereby granted")
            );
        }
    }
}
