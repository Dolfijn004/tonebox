//! Opt-in desktop Discord presence. No account tokens, Discord HTTP calls or bot.
#[cfg(test)]
#[path = "rich_presence_tests.rs"]
mod tests;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::bridge::PlayerState;
#[path = "presence_ipc.rs"]
mod ipc;

/// Public application identity, not a Discord token. Override for development builds.
pub const DEFAULT_ID: &str = match option_env!("TONEBOX_DISCORD_APP_ID") {
    Some(id) => id,
    None => "1585278778547118163",
};
pub const DOWNLOAD: &str = "https://github.com/GekkeTovie/tonebox/releases/latest";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub avatar: bool,
    pub application_id: String,
}
impl Preferences {
    pub fn id(&self) -> Option<&str> {
        let custom = self.application_id.trim();
        let id = if custom.is_empty() {
            DEFAULT_ID
        } else {
            custom
        };
        ((17..=20).contains(&id.len())
            && !id.starts_with('0')
            && id.bytes().all(|b| b.is_ascii_digit())
            && id.parse::<u64>().is_ok())
        .then_some(id)
    }
}

fn label(s: &str) -> String {
    // Limit UTF-8 bytes, not just characters. Strip control characters/newlines from remote metadata.
    let clean: String = s.chars().filter(|c| !c.is_control()).collect();
    let s = clean.trim();
    if s.len() <= 128 {
        return s.to_owned();
    }
    let mut i = 125;
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    format!("{}…", s[..i].trim_end())
}
fn image(s: &str) -> Option<&str> {
    let path = s.strip_prefix("https://i.scdn.co/image/")?;
    ((16..=128).contains(&path.len()) && path.bytes().all(|b| b.is_ascii_hexdigit())).then_some(s)
}
fn avatar(s: &str) -> Option<&str> {
    if let Some(ok) = image(s) {
        return Some(ok);
    }
    // Spotify profile pictures have their own CDN. No account-page URLs, tokens or local paths.
    let path = s
        .strip_prefix("https://i.scdn.co/image/")
        .or_else(|| s.strip_prefix("https://image-cdn-ak.spotifycdn.com/image/"))?;
    ((16..=160).contains(&path.len())
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
    .then_some(s)
}
fn track_url(uri: &str) -> Option<String> {
    let id = uri.strip_prefix("spotify:track:")?;
    (id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| format!("https://open.spotify.com/track/{id}"))
}
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    body: Value,
    start: Option<u64>,
    end: Option<u64>,
}
impl Card {
    fn payload(&self) -> Value {
        let mut v = self.body.clone();
        if let (Some(start), Some(end)) = (self.start, self.end) {
            v["timestamps"] = json!({"start":start,"end":end});
        }
        v
    }
    fn unchanged(&self, b: &Self) -> bool {
        let near = |x: Option<u64>, y: Option<u64>| match (x, y) {
            (Some(x), Some(y)) => x.abs_diff(y) <= 1,
            (None, None) => true,
            _ => false,
        };
        self.body == b.body && near(self.start, b.start) && near(self.end, b.end)
    }
}
pub fn card(p: &Preferences, s: &PlayerState, progress: f64, now: u64) -> Option<Card> {
    if !p.enabled || !s.playing || s.ad || s.buffering || s.private_session != Some(false) {
        return None;
    }
    let url = track_url(&s.uri)?;
    let title = label(&s.name);
    if title.is_empty() {
        return None;
    }
    let artists = s
        .artists
        .iter()
        .map(|a| a.name.trim())
        .filter(|a| !a.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let album = s.album.name.trim();
    let byline = match (artists.is_empty(), album.is_empty()) {
        (false, false) => format!("{artists} · {album}"),
        (false, true) => artists,
        (true, false) => album.to_owned(),
        (true, true) => "On Spotify".to_owned(),
    };
    let mut v = json!({"type":2, "details":title, "state":label(&byline),
        "buttons":[{"label":"Listen on Spotify","url":url},{"label":"Download ToneBox","url":DOWNLOAD}]});
    // Native Discord badges overlay the cover: never apply an avatar or brand mark over cover art.
    // When the listener chooses the portrait layout, show the portrait instead of altering artwork.
    let portrait = p.avatar.then(|| avatar(&s.profile_image)).flatten();
    let cover = image(&s.big).or_else(|| image(&s.img));
    if let Some(src) = portrait.or(cover) {
        v["assets"] = json!({"large_image":src,"large_text": if portrait.is_some() {"Spotify profile".into()} else if album.is_empty() {"Spotify artwork".into()} else {label(album)}});
    }
    let timing = (progress.is_finite()
        && s.dur.is_finite()
        && s.dur > 0.
        && s.dur <= 86_400_000.
        && progress >= 0.
        && progress < s.dur)
        .then(|| {
            let start = now.saturating_sub((progress / 1000.) as u64);
            (start, start.saturating_add((s.dur / 1000.).ceil() as u64))
        });
    if s.dur.is_finite() && s.dur > 0. && progress >= s.dur {
        return None;
    }
    Some(Card {
        body: v,
        start: timing.map(|x| x.0),
        end: timing.map(|x| x.1),
    })
}

fn unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Clone, Default)]
struct Target {
    id: String,
    card: Option<Card>,
}
#[derive(Default)]
pub struct Service {
    tx: Option<mpsc::Sender<Target>>,
    state: Arc<Mutex<&'static str>>,
}
impl Service {
    pub fn status(&self) -> &'static str {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn sync(&mut self, p: &Preferences, live: Option<(&PlayerState, f64)>) {
        let Some(id) = p.id().filter(|_| p.enabled) else {
            if let Some(tx) = &self.tx {
                let _ = tx.send(Target::default());
            }
            return;
        };
        let latest = Target {
            id: id.to_owned(),
            card: live.and_then(|(s, pos)| card(p, s, pos, unix())),
        };
        if latest.card.is_none() && self.tx.is_none() {
            return;
        }
        let tx = self.tx.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let status = self.state.clone();
            std::thread::spawn(move || worker(rx, status));
            tx
        });
        let _ = tx.send(latest);
    }
}
trait PresenceConnection {
    fn set(&mut self, value: Value) -> std::io::Result<()>;
    fn clear(&mut self) -> std::io::Result<()>;
    fn poll(&mut self) -> std::io::Result<()>;
}
impl PresenceConnection for ipc::Session {
    fn set(&mut self, v: Value) -> std::io::Result<()> {
        ipc::Session::set(self, v)
    }
    fn clear(&mut self) -> std::io::Result<()> {
        ipc::Session::clear(self)
    }
    fn poll(&mut self) -> std::io::Result<()> {
        ipc::Session::poll(self)
    }
}
struct Timing {
    poll: Duration,
    retry: Duration,
    cooldown: Duration,
    stale: Duration,
}
fn worker(rx: mpsc::Receiver<Target>, status: Arc<Mutex<&'static str>>) {
    run(
        rx,
        status,
        ipc::Session::connect,
        Timing {
            poll: Duration::from_millis(250),
            retry: Duration::from_secs(8),
            cooldown: Duration::from_secs(5),
            stale: Duration::from_secs(16),
        },
    )
}
fn run<C: PresenceConnection>(
    rx: mpsc::Receiver<Target>,
    status: Arc<Mutex<&'static str>>,
    mut connect: impl FnMut(&str) -> std::io::Result<C>,
    time: Timing,
) {
    let note = |s| *status.lock().unwrap_or_else(|e| e.into_inner()) = s;
    let mut target = Target::default();
    let mut applied: Option<Card> = None;
    let mut conn: Option<C> = None;
    let mut id = String::new();
    let mut retry = Instant::now();
    let mut allowed = Instant::now();
    let mut last_input = Instant::now();
    loop {
        let idle = if conn.is_none() && target.card.is_none() {
            Duration::from_secs(3600)
        } else {
            time.poll
        };
        match rx.recv_timeout(idle) {
            Ok(t) => {
                target = t;
                for t in rx.try_iter() {
                    target = t;
                }
                last_input = Instant::now();
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if target.card.as_ref().is_some_and(|c| {
            last_input.elapsed() > time.stale || c.end.is_some_and(|e| unix() >= e)
        }) {
            target.card = None;
        }
        if target.card.is_none() || target.id != id {
            if let Some(mut old) = conn.take() {
                let _ = old.clear();
            }
            applied = None;
            if target.id != id {
                id = target.id.clone();
                retry = Instant::now();
                allowed = retry;
            }
            if target.card.is_none() {
                note("Nothing shared.");
                continue;
            }
        }
        if conn.is_none() {
            if Instant::now() < retry {
                continue;
            }
            retry = Instant::now() + time.retry;
            match connect(&id) {
                Ok(s) => {
                    conn = Some(s);
                    applied = None;
                }
                Err(_) => {
                    note("Waiting for Discord desktop or a valid application ID.");
                    continue;
                }
            }
            // A pause/disable can arrive while Discord prepares its READY reply: drain before publishing.
            continue;
        }
        let s = conn.as_mut().unwrap();
        let c = target.card.as_ref().unwrap();
        let result =
            if applied.as_ref().is_none_or(|a| !a.unchanged(c)) && Instant::now() >= allowed {
                s.set(c.payload()).map(|()| {
                    applied = Some(c.clone());
                    allowed = Instant::now() + time.cooldown;
                    note("Discord accepted this track.");
                })
            } else {
                s.poll()
            };
        if result.is_err() {
            conn = None;
            applied = None;
            retry = Instant::now() + time.retry;
            note("Discord disconnected. Reconnecting…");
        }
    }
    if let Some(mut s) = conn {
        let _ = s.clear();
    }
    note("Nothing shared.");
}
