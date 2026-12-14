//! Two clocks a listener needs, in one place: a **sleep timer** that pauses the player after a
//! while (or when the song that plays ends), and a **reminder** that starts a song the person
//! picked at a later moment.
//!
//! Both are plain deadlines. The window asks [`Timers::tick`] once a frame and does what comes
//! back, so nothing here talks to Spotify itself: the same rule as the rest of the app, where
//! only the bridge presses the player's buttons.

use std::time::{Duration, Instant};

/// What a deadline asks of the window when it comes due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Pause the player: the sleep timer ran out.
    Pause,
    /// Play this song: the reminder came due.
    Play(String),
    /// Show a notice with this text.
    Notify(String),
}

/// One deadline with the name it was given.
#[derive(Clone, Debug)]
struct Due {
    at: Instant,
    label: String,
}

impl Due {
    fn left(&self, now: Instant) -> Option<Duration> {
        Some(self.at.saturating_duration_since(now))
    }
}

/// The sleep timer and the reminder, as one small piece of state.
#[derive(Clone, Debug, Default)]
pub struct Timers {
    sleep: Option<Due>,
    /// The song to start, and its name for the notice.
    remind: Option<(Due, String)>,
}

impl Timers {
    /// Pause the player after `d`, and say so with `label` ("30 min").
    pub fn sleep_in(&mut self, now: Instant, d: Duration, label: &str) {
        self.sleep = Some(Due { at: now + d.max(Duration::from_secs(1)), label: label.to_string() });
    }

    /// Pause the player when the song that plays is over. A song that is about to end still gets a
    /// second, so the timer never fires in the same breath as this call.
    pub fn sleep_at_song_end(&mut self, now: Instant, pos_ms: f64, dur_ms: f64) {
        let left = (dur_ms - pos_ms).max(1000.0);
        self.sleep_in(now, Duration::from_millis(left as u64), "the end of this song");
    }

    /// Returns true when a sleep timer was running.
    pub fn cancel_sleep(&mut self) -> bool {
        self.sleep.take().is_some()
    }

    /// Start `uri` after `d`, shown as `label`.
    pub fn remind_in(&mut self, now: Instant, d: Duration, uri: &str, label: &str) {
        if uri.is_empty() {
            return;
        }
        self.remind = Some((Due { at: now + d.max(Duration::from_secs(1)), label: format!("{label} ({})", clock(d)) }, uri.to_string()));
    }

    /// Returns true when a reminder was waiting.
    pub fn cancel_remind(&mut self) -> bool {
        self.remind.take().is_some()
    }

    pub fn sleep_left(&self, now: Instant) -> Option<Duration> {
        self.sleep.as_ref().and_then(|d| d.left(now))
    }

    pub fn remind_left(&self, now: Instant) -> Option<Duration> {
        self.remind.as_ref().and_then(|(d, _)| d.left(now))
    }

    /// A minute or less before a clock runs out, and which clock. The window warns once, so a
    /// listener is not surprised when the music stops.
    pub fn soon(&self, now: Instant) -> Option<&'static str> {
        let minute = Duration::from_secs(60);
        if self.sleep_left(now).is_some_and(|d| d <= minute && d > Duration::ZERO) {
            return Some("sleep timer");
        }
        if self.remind_left(now).is_some_and(|d| d <= minute && d > Duration::ZERO) {
            return Some("reminder");
        }
        None
    }

    /// Something is waiting, so the window has to keep asking.
    pub fn busy(&self) -> bool {
        self.sleep.is_some() || self.remind.is_some()
    }

    /// What came due since the last call. A deadline is used up once: it comes back at most once.
    pub fn tick(&mut self, now: Instant) -> Vec<Action> {
        let mut out = Vec::new();
        let sleep_past = self.sleep.as_ref().is_some_and(|d| now >= d.at);
        if sleep_past {
            let label = self.sleep.take().map(|d| d.label).unwrap_or_default();
            out.push(Action::Pause);
            out.push(Action::Notify(format!("Sleep timer: paused ({label})")));
        }
        let remind_past = self.remind.as_ref().is_some_and(|(d, _)| now >= d.at);
        if remind_past {
            let (label, uri) = self.remind.take().map(|(d, u)| (d.label, u)).unwrap_or_default();
            out.push(Action::Play(uri));
            out.push(Action::Notify(format!("Reminder: {label}")));
        }
        out
    }
}

/// A length as a clock: `7:12`, or `1:02:03` past an hour. Minutes are padded under an hour, so a
/// countdown does not jump about in width.
pub fn clock(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_countdown_reads_as_a_clock() {
        assert_eq!(clock(Duration::from_secs(0)), "00:00");
        assert_eq!(clock(Duration::from_secs(432)), "07:12");
        assert_eq!(clock(Duration::from_secs(3661)), "1:01:01");
    }

    #[test]
    fn the_sleep_timer_pauses_once() {
        let now = Instant::now();
        let mut t = Timers::default();
        t.sleep_in(now, Duration::from_secs(30), "30 min");
        assert!(t.busy());
        assert_eq!(t.sleep_left(now), Some(Duration::from_secs(30)));
        assert!(t.tick(now).is_empty(), "nothing is due yet");
        let acts = t.tick(now + Duration::from_secs(31));
        assert!(acts.contains(&Action::Pause), "the player is paused");
        assert!(t.tick(now + Duration::from_secs(60)).is_empty(), "a deadline is used up once");
        assert!(!t.busy());
    }

    #[test]
    fn a_reminder_starts_the_song_it_names() {
        let now = Instant::now();
        let mut t = Timers::default();
        t.remind_in(now, Duration::from_secs(10), "spotify:track:abc", "Never Gonna Give You Up");
        assert!(t.remind_label().unwrap().starts_with("Never Gonna Give You Up"));
        let acts = t.tick(now + Duration::from_secs(11));
        assert!(acts.contains(&Action::Play("spotify:track:abc".into())), "the song starts");
        assert!(t.remind_left(now).is_none());
    }

    #[test]
    fn a_cancelled_timer_never_fires() {
        let now = Instant::now();
        let mut t = Timers::default();
        t.sleep_in(now, Duration::from_secs(5), "5 min");
        t.remind_in(now, Duration::from_secs(5), "spotify:track:abc", "Song");
        assert!(t.cancel_sleep());
        assert!(t.cancel_remind());
        assert!(!t.cancel_sleep(), "a second cancel finds nothing");
        assert!(t.tick(now + Duration::from_secs(60)).is_empty());
    }

    #[test]
    fn the_sleep_timer_can_follow_the_song() {
        let now = Instant::now();
        let mut t = Timers::default();
        t.sleep_at_song_end(now, 120_000.0, 180_000.0);
        assert_eq!(t.sleep_left(now), Some(Duration::from_secs(60)));
        assert!(t.tick(now + Duration::from_secs(59)).is_empty(), "the song still plays for a minute");
        t.sleep_at_song_end(now, 180_000.0, 180_000.0);
        assert_eq!(t.sleep_left(now), Some(Duration::from_secs(1)), "a song at its end still gets a second");
    }

    #[test]
    fn a_timer_can_be_set_again_after_it_was_cancelled() {
        let now = Instant::now();
        let mut t = Timers::default();
        t.sleep_in(now, Duration::from_secs(600), "10 min");
        assert!(t.cancel_sleep());
        t.sleep_in(now, Duration::from_secs(120), "2 min");
        assert_eq!(t.sleep_left(now), Some(Duration::from_secs(120)), "the new deadline counts, not the old one");
        assert!(t.tick(now + Duration::from_secs(130)).contains(&Action::Pause));
    }

    #[test]
    fn a_reminder_without_a_song_is_refused() {
        let now = Instant::now();
        let mut t = Timers::default();
        t.remind_in(now, Duration::from_secs(60), "", "nothing");
        assert!(!t.busy(), "there is nothing to start");
    }

    #[test]
    fn both_clocks_can_come_due_at_once() {
        let now = Instant::now();
        let mut t = Timers::default();
        t.sleep_in(now, Duration::from_secs(5), "5 min");
        t.remind_in(now, Duration::from_secs(5), "spotify:track:abc", "Song");
        let acts = t.tick(now + Duration::from_secs(6));
        assert!(acts.contains(&Action::Pause));
        assert!(acts.contains(&Action::Play("spotify:track:abc".into())));
        assert!(!t.busy(), "both are used up");
    }

    #[test]
    fn under_an_hour_the_minutes_are_padded() {
        assert_eq!(clock(Duration::from_secs(59 * 60)), "59:00");
        assert_eq!(clock(Duration::from_secs(60 * 60)), "1:00:00");
        assert_eq!(clock(Duration::from_secs(5)), "00:05");
    }

    #[test]
    fn the_warning_comes_in_the_last_minute_only() {
        let now = Instant::now();
        let mut t = Timers::default();
        t.sleep_in(now, Duration::from_secs(120), "2 min");
        assert_eq!(t.soon(now), None, "two minutes is too early to warn");
        assert_eq!(t.soon(now + Duration::from_secs(70)), Some("sleep timer"));
        t.cancel_sleep();
        t.remind_in(now, Duration::from_secs(45), "spotify:track:abc", "Song");
        assert_eq!(t.soon(now), Some("reminder"));
    }
}
