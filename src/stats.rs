//! Listening figures for the Stats page: what this account saved, how much music that is, who it
//! keeps coming back to, and what it played lately.
//!
//! Everything is read from the two lists the app already gets from Spotify (Liked Songs and the
//! play history), so nothing new is asked of the player and nothing leaves the computer.

use eframe::egui::{self, Align2, Color32, Rect, Sense, Vec2, pos2, vec2};

use crate::bridge::Track;
use crate::spicetify::Palette;
use crate::ui_kit::{bold, regular, text_clip, with_alpha};

/// One name with how often it turns up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Top {
    pub name: String,
    pub count: usize,
}

/// What the page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub liked: usize,
    pub liked_ms: f64,
    pub liked_artists: usize,
    pub recent: usize,
    pub recent_ms: f64,
    /// How often an artist is named over the whole saved list, so a row can show its share.
    pub liked_mentions: usize,
    /// The same for the songs played lately.
    pub recent_mentions: usize,
    /// Artists of the saved songs, most saved first.
    pub top_liked: Vec<Top>,
    /// Artists of the songs played lately, most heard first.
    pub top_recent: Vec<Top>,
}

/// How many names each list keeps.
const TOP: usize = 8;

/// Counts each artist of these songs, most first, with how often an artist is named in the list as
/// a whole (which is more than the eight names the page keeps).
fn count_artists(tracks: &[Track]) -> (Vec<Top>, usize) {
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for t in tracks {
        for a in &t.artists {
            let name = a.name.trim();
            if name.is_empty() {
                continue;
            }
            *seen.entry(name.to_string()).or_insert(0) += 1;
        }
    }
    let mentions = seen.values().sum();
    let mut out: Vec<Top> = seen.into_iter().map(|(name, count)| Top { name, count }).collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    out.truncate(TOP);
    (out, mentions)
}

/// The figures for these two lists. A list the app has not read yet is simply empty.
pub fn build(liked: &[Track], recent: &[Track]) -> Stats {
    let (top_liked, liked_mentions) = count_artists(liked);
    let (top_recent, recent_mentions) = count_artists(recent);
    Stats {
        liked: liked.len(),
        liked_ms: liked.iter().map(|t| t.ms).sum(),
        liked_artists: distinct_artists(liked),
        recent: recent.len(),
        recent_ms: recent.iter().map(|t| t.ms).sum(),
        liked_mentions,
        recent_mentions,
        top_liked,
        top_recent,
    }
}

/// How many different artists these songs name, however many the page lists.
fn distinct_artists(tracks: &[Track]) -> usize {
    let mut names: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for t in tracks {
        for a in &t.artists {
            let name = a.name.trim();
            if !name.is_empty() {
                names.insert(name);
            }
        }
    }
    names.len()
}

/// A length of music in hours: `12.4 h`, or `48 min` when there is less than an hour.
pub fn hours_text(ms: f64) -> String {
    let minutes = ms / 60_000.0;
    if minutes < 60.0 { format!("{minutes:.0} min") } else { format!("{:.1} h", minutes / 60.0) }
}

/// One name's part of the whole column, as a whole percent: `42%`.
pub fn share(count: usize, total: usize) -> String {
    if total == 0 {
        return "0%".into();
    }
    format!("{:.0}%", count as f64 / total as f64 * 100.0)
}

/// The Stats page: four figures on top, then the artists behind them.
pub fn page(ui: &mut egui::Ui, s: &Stats, pal: &Palette) {
    let text: Color32 = pal.get("text");
    let sub: Color32 = pal.get("subtext");
    let accent: Color32 = pal.get("accent");
    let card: Color32 = pal.get("card");
    let pad = 32.0;
    let nothing_yet = s.liked == 0 && s.recent == 0;
    egui::ScrollArea::vertical().id_salt("stats").auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("Your listening").font(bold(28.0)).color(text));
                ui.label(
                    egui::RichText::new("Read from your Liked Songs and from the songs Spotify says you played lately. Nothing leaves this computer.")
                        .font(regular(14.0))
                        .color(sub),
                );
            });
        });
        if nothing_yet {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.label(egui::RichText::new("Nothing has been read yet. Both lists are asked for when this page opens, so they appear here in a moment.").font(regular(14.0)).color(sub));
            });
        }
        ui.add_space(20.0);
        let wide = (ui.available_width() - pad * 2.0).max(320.0);
        let cells = [
            (format!("{}", s.liked), "liked songs".to_string()),
            (hours_text(s.liked_ms), "of music saved".to_string()),
            (format!("{}", s.liked_artists), "artists in there".to_string()),
            (hours_text(s.recent_ms), format!("over the last {} plays", s.recent)),
        ];
        let gap = 12.0;
        let cw = ((wide - gap * 3.0) / 4.0).max(120.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.spacing_mut().item_spacing.x = gap;
            for (big, small) in &cells {
                let (r, _) = ui.allocate_exact_size(vec2(cw, 92.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(r, 8.0, with_alpha(card, 0.9));
                text_clip(p, pos2(r.left() + 16.0, r.top() + 34.0), Align2::LEFT_CENTER, big, bold(28.0), text, cw - 32.0);
                text_clip(p, pos2(r.left() + 16.0, r.top() + 64.0), Align2::LEFT_CENTER, small, regular(13.0), sub, cw - 32.0);
            }
        });
        ui.add_space(28.0);
        let col_w = ((wide - gap) / 2.0).max(220.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.spacing_mut().item_spacing.x = gap;
            top_column(ui, col_w, "Most saved artists", &s.top_liked, s.liked_mentions, text, sub, accent, "Nothing saved yet.");
            top_column(ui, col_w, "Often played lately", &s.top_recent, s.recent_mentions, text, sub, accent, "Nothing played yet.");
        });
        ui.add_space(32.0);
    });
}

/// One column of names, each with a bar for how often it turns up and its share of the column.
fn top_column(ui: &mut egui::Ui, w: f32, title: &str, list: &[Top], mentions: usize, text: Color32, sub: Color32, accent: Color32, empty: &str) {
    ui.vertical(|ui| {
        ui.set_width(w);
        ui.label(egui::RichText::new(title).font(bold(18.0)).color(text));
        ui.add_space(8.0);
        if list.is_empty() {
            ui.label(egui::RichText::new(empty).font(regular(14.0)).color(sub));
            return;
        }
        let most = list.iter().map(|t| t.count).max().unwrap_or(1).max(1) as f32;
        for t in list {
            let (r, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
            let p = ui.painter();
            text_clip(p, pos2(r.left(), r.center().y), Align2::LEFT_CENTER, &t.name, regular(14.0), text, w - 122.0);
            let bar_w = (w - 84.0).max(40.0);
            let track = Rect::from_min_size(pos2(r.left() + 4.0, r.bottom() - 6.0), vec2(bar_w, 3.0));
            p.rect_filled(track, 1.5, with_alpha(sub, 0.25));
            let fill = bar_w * (t.count as f32 / most);
            p.rect_filled(Rect::from_min_size(track.min, Vec2::new(fill.max(2.0), 3.0)), 1.5, accent);
            p.text(pos2(r.right(), r.center().y), Align2::RIGHT_CENTER, format!("{} · {}", t.count, share(t.count, mentions)), regular(13.0), with_alpha(sub, 0.9));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::Named;

    fn track(name: &str, artists: &[&str], ms: f64) -> Track {
        Track {
            uri: format!("spotify:track:{name}"),
            name: name.to_string(),
            artists: artists.iter().map(|a| Named { name: a.to_string(), uri: format!("spotify:artist:{a}") }).collect(),
            ms,
            ..Default::default()
        }
    }

    #[test]
    fn the_list_counts_every_artist_it_meets() {
        let liked = vec![
            track("a", &["Queen"], 200_000.0),
            track("b", &["Queen", "David Bowie"], 180_000.0),
            track("c", &["David Bowie"], 190_000.0),
        ];
        let s = build(&liked, &[]);
        assert_eq!(s.liked, 3);
        assert_eq!(s.liked_ms, 570_000.0);
        assert_eq!(s.top_liked, vec![Top { name: "David Bowie".into(), count: 2 }, Top { name: "Queen".into(), count: 2 }]);
        assert_eq!(s.liked_artists, 2);
        assert_eq!(s.liked_mentions, 4, "four artist names over three songs");
    }

    #[test]
    fn the_most_played_name_comes_first() {
        let recent = vec![track("a", &["A"], 1000.0), track("b", &["A"], 1000.0), track("c", &["B"], 1000.0)];
        let s = build(&[], &recent);
        assert_eq!(s.recent, 3);
        assert_eq!(s.top_recent.first().map(|t| t.name.as_str()), Some("A"));
        assert_eq!(share(2, s.recent_mentions), "67%");
    }

    #[test]
    fn an_empty_history_is_not_an_error() {
        let s = build(&[], &[]);
        assert_eq!(s.liked, 0);
        assert_eq!(s.recent, 0);
        assert_eq!(s.liked_mentions, 0);
        assert!(s.top_liked.is_empty() && s.top_recent.is_empty());
        assert_eq!(hours_text(0.0), "0 min");
        assert_eq!(share(0, 0), "0%");
    }

    #[test]
    fn a_length_of_music_reads_in_hours() {
        assert_eq!(hours_text(48.0 * 60_000.0), "48 min");
        assert_eq!(hours_text(12.4 * 3_600_000.0), "12.4 h");
        assert_eq!(hours_text(59.7 * 60_000.0), "60 min", "just under an hour still says minutes");
        assert_eq!(hours_text(60.0 * 60_000.0), "1.0 h");
    }

    #[test]
    fn a_long_list_keeps_the_eight_most_heard() {
        let recent: Vec<Track> = (0..20).map(|i| track(&format!("t{i}"), &[&format!("a{i}")], 1000.0)).collect();
        let s = build(&[], &recent);
        assert_eq!(s.top_recent.len(), 8, "the page lists eight names");
        assert_eq!(s.recent_mentions, 20, "but the shares are counted over all of them");
        assert_eq!(s.liked_artists, 0);
    }

    #[test]
    fn one_song_can_name_three_artists() {
        let s = build(&[track("a", &["One", "Two", "Three"], 1000.0)], &[]);
        assert_eq!(s.liked_artists, 3);
        assert_eq!(s.top_liked.len(), 3);
        assert_eq!(share(1, s.liked_mentions), "33%");
    }

    #[test]
    fn a_name_with_spaces_or_no_name_at_all_is_handled() {
        let long = "The Very Long Name Of A Band That Goes On And On";
        let s = build(&[track("a", &["  "], 1000.0), track("b", &[long], 1000.0)], &[]);
        assert_eq!(s.liked, 2, "the song without an artist still counts as a song");
        assert_eq!(s.liked_artists, 1, "an empty name is not an artist");
        assert_eq!(s.top_liked.first().map(|t| t.name.as_str()), Some(long));
    }

    #[test]
    fn a_share_is_whole_percents() {
        assert_eq!(share(1, 3), "33%");
        assert_eq!(share(3, 3), "100%");
        assert_eq!(share(0, 5), "0%");
    }
}
