//! Explainable playlist recommendations.
//!
//! Spotify's own playlist continuation list (`playlistextender/extendp`) supplies the candidate
//! tracks. This module ranks them against the playlist: artist affinity, song length and, when
//! available, audio analysis proxies for tempo, energy and mood. Audio features are optional, so
//! the same code works with a metadata-only fallback and says so in the returned basis text.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use serde::{Deserialize, Serialize};

use crate::bridge::Track;

/// The most suggestions shown under a playlist.
pub const MAX_SUGGESTIONS: usize = 8;
/// Avoid filling the list with one artist.
pub const MAX_PER_ARTIST: usize = 2;

/// The measured audio proxies for one track. `energy` and `mood` are 0..1 proxies derived by the
/// bridge from Spotify's audio analysis: energy from loudness, mood from major/minor key.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct AudioFit {
    #[serde(default)]
    pub tempo: Option<f64>,
    #[serde(default)]
    pub energy: Option<f64>,
    #[serde(default)]
    pub mood: Option<f64>,
}

/// One candidate from the bridge, with its track metadata and optional audio proxies.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct RecCandidate {
    #[serde(flatten)]
    pub track: Track,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub audio: Option<AudioFit>,
}

/// Audio proxies measured for a sample of the playlist's own songs.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct SeedAudio {
    #[serde(default)]
    pub uri: String,
    #[serde(flatten)]
    pub fit: AudioFit,
}

/// What the bridge sends back for a playlist: candidates, sampled seed audio and the source.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct RecPayload {
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub candidates: Vec<RecCandidate>,
    #[serde(default)]
    pub seed_audio: Vec<SeedAudio>,
    #[serde(default)]
    pub seed_total: usize,
}

/// One ranked suggestion with short visible reasons.
#[derive(Clone)]
pub struct Suggestion {
    pub track: Track,
    pub score: f32,
    pub reasons: Vec<String>,
    pub confidence: &'static str,
    pub source: String,
}

/// The suggestions for one playlist and how they were made.
#[derive(Clone)]
pub struct RecommendationSet {
    pub items: Vec<Suggestion>,
    pub basis: String,
    pub using_audio: bool,
    /// How many seed songs had usable audio analysis.
    pub feature_tracks: usize,
}

/// A stable short fingerprint of the playlist track list. It changes when a song is added or removed.
pub fn playlist_fingerprint(tracks: &[Track]) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for t in tracks {
        t.uri.hash(&mut h);
        t.uid.hash(&mut h);
    }
    format!("{:016x}:{}", h.finish(), tracks.len())
}

/// A fit counts only when all three proxies were measured. A missing field stays `None`
/// instead of becoming a neutral value that looks measured.
fn valid_audio(a: &AudioFit) -> bool {
    a.tempo.is_some_and(|t| t.is_finite() && (40.0..=240.0).contains(&t))
        && a.energy.is_some_and(|e| e.is_finite() && (0.0..=1.0).contains(&e))
        && a.mood.is_some_and(|m| m.is_finite() && (0.0..=1.0).contains(&m))
}

fn artist_key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn fmt_duration(ms: f64) -> String {
    let total = (ms.max(0.0) / 1000.0).round() as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

/// Rank Spotify's candidates for this playlist. Every suggestion carries at least one short
/// reason; when audio data is missing the basis text tells the person that tempo and mood are
/// estimated.
pub fn build_recommendations(seed: &[Track], payload: &RecPayload) -> RecommendationSet {
    let seed_uris: HashSet<&str> = seed.iter().map(|t| t.uri.as_str()).filter(|u| !u.is_empty()).collect();

    // Artist affinity: primary artists count fully; featured artists count a little.
    let mut seed_artists: HashMap<String, f32> = HashMap::new();
    for t in seed {
        for (i, a) in t.artists.iter().enumerate() {
            let key = artist_key(&a.name);
            if key.is_empty() {
                continue;
            }
            *seed_artists.entry(key).or_insert(0.0) += if i == 0 { 1.0 } else { 0.4 };
        }
    }

    // Seed audio aggregate and average length.
    let valid_seed_audio: Vec<&SeedAudio> = payload.seed_audio.iter().filter(|s| valid_audio(&s.fit)).collect();
    let feature_tracks = valid_seed_audio.len();
    let target_audio = if valid_seed_audio.is_empty() {
        None
    } else {
        let n = valid_seed_audio.len() as f64;
        let avg = |pick: fn(&AudioFit) -> Option<f64>| {
            valid_seed_audio.iter().map(|s| pick(&s.fit).unwrap_or(0.0)).sum::<f64>() / n
        };
        Some(AudioFit {
            tempo: Some(avg(|a| a.tempo)),
            energy: Some(avg(|a| a.energy)),
            mood: Some(avg(|a| a.mood)),
        })
    };
    let lengths: Vec<f64> = seed.iter().map(|t| t.ms).filter(|ms| *ms > 0.0).collect();
    let avg_ms = if lengths.is_empty() { 0.0 } else { lengths.iter().sum::<f64>() / lengths.len() as f64 };

    let using_audio = feature_tracks >= 2 && payload.candidates.iter().any(|c| c.audio.as_ref().is_some_and(valid_audio));
    let mut seen: HashSet<String> = HashSet::new();
    let mut ranked: Vec<(Suggestion, String)> = Vec::new();

    for cand in &payload.candidates {
        let uri = cand.track.uri.trim();
        if !uri.starts_with("spotify:track:") || cand.track.name.trim().is_empty() || seed_uris.contains(uri) {
            continue;
        }
        if !seen.insert(uri.to_string()) {
            continue;
        }
        let track = cand.track.clone();
        let source = if cand.source.trim().is_empty() { payload.source.trim().to_string() } else { cand.source.trim().to_string() };
        let src_lower = source.to_lowercase();
        let base = match src_lower.as_str() {
            "spotify" => 0.33,
            "artist" => 0.10,
            _ => 0.05,
        };

        // Artist overlap: choose the strongest matching artist of this candidate.
        let mut overlap: Option<(String, f32)> = None;
        for a in &track.artists {
            let key = artist_key(&a.name);
            if let Some(w) = seed_artists.get(&key) {
                if overlap.as_ref().is_none_or(|(_, best)| *w > *best) {
                    overlap = Some((a.name.trim().to_string(), *w));
                }
            }
        }
        let artist_component = if overlap.is_some() { 0.25 } else { 0.0 };

        let cand_audio = cand.audio.as_ref().filter(|a| valid_audio(a));
        let target = target_audio.as_ref();

        let (tempo_fit, energy_fit, mood_fit) = match (using_audio, target, cand_audio) {
            (true, Some(t), Some(a)) => (
                1.0 - ((a.tempo.unwrap_or(0.0) - t.tempo.unwrap_or(0.0)).abs() / 50.0).min(1.0),
                1.0 - (a.energy.unwrap_or(0.0) - t.energy.unwrap_or(0.0)).abs().min(1.0),
                1.0 - (a.mood.unwrap_or(0.0) - t.mood.unwrap_or(0.0)).abs().min(1.0),
            ),
            _ => (0.35, 0.35, 0.35),
        };
        let duration_fit = if avg_ms > 0.0 && track.ms > 0.0 {
            1.0 - ((track.ms - avg_ms).abs() / 180_000.0).min(1.0)
        } else {
            0.35
        };
        let score = (base
            + artist_component
            + 0.15 * tempo_fit
            + 0.10 * energy_fit
            + 0.05 * mood_fit
            + 0.12 * duration_fit)
            .clamp(0.0, 1.0) as f32;

        let mut reasons: Vec<String> = Vec::new();
        if let Some((name, _)) = &overlap {
            reasons.push(format!("More from {name}, already in this playlist"));
        }
        if using_audio {
            if let (Some(t), Some(a)) = (target, cand_audio) {
                let (tt, te, tm) = (t.tempo.unwrap_or(0.0), t.energy.unwrap_or(0.0), t.mood.unwrap_or(0.0));
                if (a.tempo.unwrap_or(0.0) - tt).abs() <= 10.0 {
                    reasons.push(format!("Tempo close to the playlist (~{tt:.0} BPM)"));
                }
                if (a.energy.unwrap_or(0.0) - te).abs() <= 0.15 {
                    reasons.push("Similar energy to the playlist".to_string());
                }
                if (a.mood.unwrap_or(0.0) - tm).abs() <= 0.20 {
                    reasons.push("Similar mood to the playlist".to_string());
                }
            }
        }
        if src_lower == "spotify" {
            reasons.push("Spotify recommends it for this playlist".to_string());
        } else if src_lower == "artist" {
            let name = track.artists.first().map(|a| a.name.trim()).filter(|n| !n.is_empty()).unwrap_or("an artist in this playlist");
            reasons.push(format!("Top track from {name}, an artist in this playlist"));
        }
        if avg_ms > 0.0 && track.ms > 0.0 && (track.ms - avg_ms).abs() / avg_ms <= 0.15 {
            reasons.push(format!("Song length close to the playlist average ({})", fmt_duration(avg_ms)));
        }
        if reasons.is_empty() {
            reasons.push("Fits the playlist's artists and song length".to_string());
        }
        reasons.truncate(3);

        let confidence = if using_audio && cand_audio.is_some() && feature_tracks >= 3 {
            "High"
        } else if using_audio || src_lower == "spotify" || src_lower == "artist" {
            "Medium"
        } else {
            "Low"
        };

        let primary_key = track.artists.first().map(|a| artist_key(&a.name)).unwrap_or_default();
        ranked.push((
            Suggestion { track, score, reasons, confidence, source: source.clone() },
            primary_key,
        ));
    }

    ranked.sort_by(|(a, _), (b, _)| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.track.name.to_lowercase().cmp(&b.track.name.to_lowercase()))
            .then_with(|| a.track.uri.cmp(&b.track.uri))
    });

    let mut items: Vec<Suggestion> = Vec::new();
    let mut per_artist: HashMap<String, usize> = HashMap::new();
    for (s, primary_key) in ranked {
        if items.len() >= MAX_SUGGESTIONS {
            break;
        }
        if !primary_key.is_empty() {
            let count = per_artist.entry(primary_key).or_insert(0);
            if *count >= MAX_PER_ARTIST {
                continue;
            }
            *count += 1;
        }
        items.push(s);
    }

    let payload_source = payload.source.trim().to_lowercase();
    let basis = if using_audio {
        "Based on tempo, energy and mood from Spotify's audio analysis, plus the artists in this playlist.".to_string()
    } else if payload_source == "spotify" {
        "Spotify's playlist suggestions, ranked by artists and song length. Tempo and mood audio data was not available, so those are estimated.".to_string()
    } else {
        "Based on the artists and song length. Tempo and mood audio data was not available, so those are estimated.".to_string()
    };

    RecommendationSet { items, basis, using_audio, feature_tracks }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::Named;

    fn named(name: &str, uri: &str) -> Named {
        Named { name: name.into(), uri: uri.into() }
    }

    fn track(uri: &str, name: &str, artist: &str, artist_uri: &str, ms: f64) -> Track {
        Track {
            uri: uri.into(),
            name: name.into(),
            artists: vec![named(artist, artist_uri)],
            ms,
            ..Default::default()
        }
    }

    fn candidate(t: Track, source: &str, audio: Option<AudioFit>) -> RecCandidate {
        RecCandidate { track: t, source: source.into(), audio }
    }

    #[test]
    fn same_artist_and_close_tempo_ranks_first_with_reasons() {
        let seed = vec![track("spotify:track:pressure", "Pressure", "MIESS", "spotify:artist:miess", 200_000.0)];
        let payload = RecPayload {
            source: "spotify".into(),
            candidates: vec![
                candidate(
                    track("spotify:track:a", "Pressure Again", "MIESS", "spotify:artist:miess", 205_000.0),
                    "spotify",
                    Some(AudioFit { tempo: Some(122.0), energy: Some(0.8), mood: Some(0.7) }),
                ),
                candidate(track("spotify:track:b", "Unrelated", "Other", "spotify:artist:other", 40_000.0), "spotify", None),
            ],
            seed_audio: vec![
                SeedAudio { uri: "spotify:track:s1".into(), fit: AudioFit { tempo: Some(124.0), energy: Some(0.78), mood: Some(0.68) } },
                SeedAudio { uri: "spotify:track:s2".into(), fit: AudioFit { tempo: Some(120.0), energy: Some(0.82), mood: Some(0.72) } },
                SeedAudio { uri: "spotify:track:s3".into(), fit: AudioFit { tempo: Some(123.0), energy: Some(0.80), mood: Some(0.70) } },
            ],
            seed_total: 1,
        };
        let set = build_recommendations(&seed, &payload);
        assert_eq!(set.items.len(), 2);
        let top = &set.items[0];
        assert_eq!(top.track.uri, "spotify:track:a");
        assert!(top.score > set.items[1].score);
        assert_eq!(top.confidence, "High");
        assert!(top.reasons.iter().any(|r| r == "More from MIESS, already in this playlist"), "{:?}", top.reasons);
        assert!(top.reasons.iter().any(|r| r == "Tempo close to the playlist (~122 BPM)"), "{:?}", top.reasons);
        assert!(set.using_audio);
        assert_eq!(set.feature_tracks, 3);
        assert!(set.basis.contains("audio analysis"));
    }

    #[test]
    fn metadata_fallback_without_audio_is_honest() {
        let seed = vec![track("spotify:track:pressure", "Pressure", "MIESS", "spotify:artist:miess", 200_000.0)];
        let payload = RecPayload {
            source: "spotify".into(),
            candidates: vec![candidate(
                track("spotify:track:a", "Pressure Again", "MIESS", "spotify:artist:miess", 202_000.0),
                "spotify",
                None,
            )],
            seed_audio: vec![],
            seed_total: 1,
        };
        let set = build_recommendations(&seed, &payload);
        assert_eq!(set.items.len(), 1);
        assert!(!set.using_audio);
        assert_eq!(set.feature_tracks, 0);
        assert!(set.basis.contains("not available"), "{}", set.basis);
        assert!(set.basis.contains("estimated"), "{}", set.basis);
        assert_eq!(set.items[0].confidence, "Medium");
        assert!(!set.items[0].reasons.is_empty());
        assert!(set.items[0].reasons.contains(&"Spotify recommends it for this playlist".to_string()));
    }

    #[test]
    fn existing_songs_and_duplicates_are_removed() {
        let seed = vec![track("spotify:track:seed", "Seed", "A", "spotify:artist:a", 180_000.0)];
        let payload = RecPayload {
            source: "spotify".into(),
            candidates: vec![
                candidate(track("spotify:track:seed", "Seed again", "A", "spotify:artist:a", 180_000.0), "spotify", None),
                candidate(track("spotify:track:new", "New", "B", "spotify:artist:b", 180_000.0), "spotify", None),
                candidate(track("spotify:track:new", "New duplicate", "B", "spotify:artist:b", 180_000.0), "spotify", None),
                candidate(track("", "No uri", "B", "spotify:artist:b", 180_000.0), "spotify", None),
                candidate(track("spotify:track:nameless", "   ", "B", "spotify:artist:b", 180_000.0), "spotify", None),
            ],
            seed_audio: vec![],
            seed_total: 1,
        };
        let set = build_recommendations(&seed, &payload);
        assert_eq!(set.items.len(), 1);
        assert_eq!(set.items[0].track.name, "New");
    }

    #[test]
    fn suggestions_are_capped_and_spread_across_artists() {
        let seed = vec![track("spotify:track:seed", "Seed", "Seed Artist", "spotify:artist:s", 180_000.0)];
        let mut candidates = Vec::new();
        for a in 0..5 {
            for t in 0..3 {
                let artist = format!("Artist {a}");
                let uri = format!("spotify:track:{a}-{t}");
                candidates.push(candidate(track(&uri, &format!("Song {a}-{t}"), &artist, &format!("spotify:artist:{a}"), 180_000.0), "spotify", None));
            }
        }
        let payload = RecPayload { source: "spotify".into(), candidates, seed_audio: vec![], seed_total: 1 };
        let set = build_recommendations(&seed, &payload);
        assert_eq!(set.items.len(), MAX_SUGGESTIONS);
        let mut counts: HashMap<String, usize> = HashMap::new();
        for s in &set.items {
            *counts.entry(s.track.artists[0].name.clone()).or_insert(0) += 1;
        }
        assert!(counts.values().all(|n| *n <= MAX_PER_ARTIST), "{counts:?}");

        // One artist with many songs only gets MAX_PER_ARTIST places.
        let mut one = Vec::new();
        for t in 0..5 {
            one.push(candidate(track(&format!("spotify:track:one-{t}"), &format!("Same {t}"), "One Artist", "spotify:artist:one", 180_000.0), "spotify", None));
        }
        let set = build_recommendations(&seed, &RecPayload { source: "spotify".into(), candidates: one, seed_audio: vec![], seed_total: 1 });
        assert_eq!(set.items.len(), MAX_PER_ARTIST);
    }

    #[test]
    fn fingerprint_changes_when_a_song_is_added() {
        let mut seed = vec![track("spotify:track:a", "A", "Artist", "spotify:artist:a", 180_000.0)];
        let before = playlist_fingerprint(&seed);
        seed.push(track("spotify:track:b", "B", "Artist", "spotify:artist:a", 180_000.0));
        let after = playlist_fingerprint(&seed);
        assert_ne!(before, after);
        assert_eq!(after, playlist_fingerprint(&seed));
    }

    #[test]
    fn missing_audio_fields_stay_none_and_do_not_claim_measurements() {
        let seed = vec![track("spotify:track:pressure", "Pressure", "MIESS", "spotify:artist:miess", 200_000.0)];
        let partial: AudioFit = serde_json::from_str(r#"{"tempo":124.0,"energy":null,"mood":null}"#).unwrap();
        let empty: AudioFit = serde_json::from_str(r#"{"tempo":124.0}"#).unwrap();
        assert_eq!(partial.energy, None);
        assert_eq!(empty.mood, None);
        let payload = RecPayload {
            source: "spotify".into(),
            candidates: vec![candidate(
                track("spotify:track:a", "Pressure Again", "MIESS", "spotify:artist:miess", 202_000.0),
                "spotify",
                Some(partial),
            )],
            seed_audio: vec![
                SeedAudio { uri: "spotify:track:s1".into(), fit: empty.clone() },
                SeedAudio { uri: "spotify:track:s2".into(), fit: empty },
            ],
            seed_total: 2,
        };
        let set = build_recommendations(&seed, &payload);
        assert!(!set.using_audio, "partial audio must not count as measured audio");
        assert_eq!(set.feature_tracks, 0);
        assert!(
            !set.items[0].reasons.iter().any(|r| r.contains("Tempo") || r.contains("energy") || r.contains("mood")),
            "{:?}", set.items[0].reasons
        );
        assert!(set.basis.contains("not available"), "{}", set.basis);
    }

    #[test]
    fn artist_fallback_reason_and_basis_are_clear() {
        let seed = vec![track("spotify:track:pressure", "Pressure", "MIESS", "spotify:artist:miess", 200_000.0)];
        let payload = RecPayload {
            source: "artist".into(),
            candidates: vec![candidate(
                track("spotify:track:other-hit", "Another Hit", "MIESS", "spotify:artist:miess", 210_000.0),
                "artist",
                None,
            )],
            seed_audio: vec![],
            seed_total: 1,
        };
        let set = build_recommendations(&seed, &payload);
        assert_eq!(set.items.len(), 1);
        assert!(set.basis.starts_with("Based on the artists and song length."), "{}", set.basis);
        assert!(set.items[0].reasons.contains(&"Top track from MIESS, an artist in this playlist".to_string()), "{:?}", set.items[0].reasons);
        assert!(set.items[0].reasons.contains(&"More from MIESS, already in this playlist".to_string()), "{:?}", set.items[0].reasons);
    }
}
