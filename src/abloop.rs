//! An A–B loop: two points on the progress bar, and the player goes back to A each time it passes
//! B. This is what Spicetify's *Loopy Loop* does, kept as a few numbers here and one seek in the
//! window: Spotify itself still plays the song.
//!
//! A loop belongs to one song. The window calls [`AbLoop::end`] when the song changes, so a loop
//! never jumps back into a song the person did not mark.

/// A loop needs at least this much time between A and B, in milliseconds: anything shorter is a
/// stutter, not a loop.
const MIN_SPAN: f64 = 1000.0;

/// Whether these two points are far enough apart to loop.
fn span_ok(a: f64, b: f64) -> bool {
    b - a >= MIN_SPAN
}

/// The two points of the loop, in milliseconds into the song.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AbLoop {
    pub a: Option<f64>,
    pub b: Option<f64>,
}

impl AbLoop {
    /// Mark A where the song is now. A new A drops an older B that would now be before it.
    pub fn set_a(&mut self, pos: f64) -> String {
        // A position that is not a number reads as the start of the song.
        let pos = if pos.is_finite() { pos.max(0.0) } else { 0.0 };
        self.a = Some(pos);
        if self.b.is_some_and(|b| b <= pos) {
            self.b = None;
        }
        format!("Loop A at {}", crate::ui_kit::fmt_ms(pos))
    }

    /// Mark B where the song is now. A song needs at least a second between A and B to loop.
    pub fn set_b(&mut self, pos: f64) -> Result<String, String> {
        let pos = if pos.is_finite() { pos.max(0.0) } else { 0.0 };
        match self.a {
            None => Err("Mark A first, then B".into()),
            Some(a) if !span_ok(a, pos) => Err("B must be at least a second after A".into()),
            Some(_) => {
                self.b = Some(pos);
                Ok(format!("Loop B at {}", crate::ui_kit::fmt_ms(pos)))
            }
        }
    }

    /// Both points are set, and far enough apart: the loop runs.
    #[cfg(test)]
    pub fn active(&self) -> bool {
        self.span().is_some()
    }

    /// Returns true when there was a point to clear.
    pub fn clear(&mut self) -> bool {
        let had = self.a.is_some() || self.b.is_some();
        self.a = None;
        self.b = None;
        had
    }

    /// The song changed, so the loop belongs to a song that no longer plays: drop it. Returns true
    /// when a loop was running, so the window can say so.
    pub fn end(&mut self) -> bool {
        self.clear()
    }

    pub fn span(&self) -> Option<(f64, f64)> {
        let (a, b) = (self.a?, self.b?);
        span_ok(a, b).then_some((a, b))
    }

    /// Where the player should go back to, when it has passed B.
    pub fn wrap(&self, pos: f64) -> Option<f64> {
        let (a, b) = self.span()?;
        (pos >= b).then_some(a)
    }

    /// The same, for a window that knows whether the song is playing: a paused player stays where
    /// the person put it, so a loop never pulls it about while nothing is heard.
    pub fn wrap_at(&self, pos: f64, playing: bool) -> Option<f64> {
        if !playing {
            return None;
        }
        self.wrap(pos)
    }

    /// Fits the loop to a song of this length, once Spotify says how long it is. A B past the end
    /// is pulled a little before it, because a song that ends first would end the loop instead of
    /// repeating it; a loop that lies wholly past the end is dropped. Returns true when it changed.
    pub fn fit(&mut self, dur: f64) -> bool {
        if dur <= 0.0 || !dur.is_finite() {
            return false;
        }
        let (Some(a), Some(b)) = (self.a, self.b) else { return false };
        if a >= dur - MIN_SPAN {
            return self.end();
        }
        if b <= dur {
            return false;
        }
        // Half a second before the end, so the jump happens while the song still plays.
        let end = (dur - 500.0).max(a + MIN_SPAN);
        if !span_ok(a, end) {
            return self.end();
        }
        self.b = Some(end);
        true
    }

    /// The two points as a share of the song, for the thin bar on the progress line.
    pub fn fractions(&self, dur: f64) -> Option<(f32, f32)> {
        if dur <= 0.0 || !dur.is_finite() {
            return None;
        }
        let a_pos = self.a?;
        let a = (a_pos / dur).clamp(0.0, 1.0) as f32;
        let b = match self.b {
            Some(b) if span_ok(a_pos, b) => (b / dur).clamp(0.0, 1.0) as f32,
            // A pair too close together is no loop, so it gets no mark either.
            Some(_) => return None,
            // Only A is set: a single mark where the part will start.
            None => a,
        };
        Some((a, b))
    }

    /// What the menu shows: `A 1:02 · B 1:30`, with a dash for a point that is not set.
    pub fn label(&self) -> String {
        let show = |v: Option<f64>| v.map(crate::ui_kit::fmt_ms).unwrap_or_else(|| "—".into());
        format!("A {} · B {}", show(self.a), show(self.b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loop_of(a: f64, b: f64) -> AbLoop {
        let mut l = AbLoop::default();
        l.set_a(a);
        l.set_b(b).expect("B after A");
        l
    }

    #[test]
    fn a_song_needs_both_points_before_it_loops() {
        let mut l = AbLoop::default();
        assert!(!l.active());
        assert!(l.set_b(30_000.0).is_err(), "B without A is refused");
        l.set_a(10_000.0);
        assert!(!l.active());
        assert!(l.set_b(10_500.0).is_err(), "half a second is too short to loop");
        assert!(l.set_b(30_000.0).is_ok());
        assert!(l.active());
    }

    #[test]
    fn the_player_goes_back_to_a_after_b() {
        let l = loop_of(10_000.0, 30_000.0);
        assert_eq!(l.wrap(15_000.0), None, "inside the loop it plays on");
        assert_eq!(l.wrap(30_000.0), Some(10_000.0), "at B it starts again");
        assert_eq!(l.wrap(31_000.0), Some(10_000.0));
    }

    #[test]
    fn a_new_a_drops_a_b_that_is_no_longer_after_it() {
        let mut l = loop_of(10_000.0, 30_000.0);
        l.set_a(40_000.0);
        assert_eq!(l.b, None, "B was before A");
        assert!(!l.active());
    }

    #[test]
    fn clearing_the_loop_says_whether_there_was_one() {
        let mut l = AbLoop::default();
        assert!(!l.clear());
        l.set_a(5_000.0);
        assert!(l.clear());
        assert_eq!(l.label(), "A — · B —");
    }

    #[test]
    fn the_bar_marks_sit_where_the_points_are() {
        let l = loop_of(30_000.0, 60_000.0);
        let (a, b) = l.fractions(120_000.0).unwrap();
        assert!((a - 0.25).abs() < 1e-6 && (b - 0.5).abs() < 1e-6);
        assert!(l.fractions(0.0).is_none(), "a song without a length has no bar");
    }

    /// Pressing B a second time moves the end of the loop; it does not start a new one.
    #[test]
    fn a_second_b_moves_the_end() {
        let mut l = loop_of(10_000.0, 30_000.0);
        assert!(l.set_b(45_000.0).is_ok());
        assert_eq!(l.span(), Some((10_000.0, 45_000.0)));
        assert_eq!(l.wrap(46_000.0), Some(10_000.0));
        assert_eq!(l.wrap(40_000.0), None, "the old end is inside the loop now");
    }

    /// A pair that is too close together never runs, even when both fields are set by hand.
    #[test]
    fn a_loop_shorter_than_a_second_never_runs() {
        let l = AbLoop { a: Some(10_000.0), b: Some(10_400.0) };
        assert!(!l.active());
        assert_eq!(l.wrap(20_000.0), None);
        assert!(l.fractions(60_000.0).is_none(), "no mark on the bar either");
    }

    /// A loop belongs to the song it was marked in: a new song ends it, once.
    #[test]
    fn a_new_song_ends_the_loop() {
        let mut l = loop_of(10_000.0, 30_000.0);
        assert!(l.end(), "there was a loop, so the window can say so");
        assert!(!l.active());
        assert!(!l.end(), "there is nothing left to end");
    }

    /// B past the end of the song would never be reached: it is pulled just before the end.
    #[test]
    fn a_loop_past_the_end_of_the_song_is_pulled_in() {
        let mut l = loop_of(10_000.0, 90_000.0);
        assert!(l.fit(60_000.0), "the end moved");
        assert_eq!(l.span(), Some((10_000.0, 59_500.0)));
        assert_eq!(l.wrap(59_600.0), Some(10_000.0), "it jumps while the song still plays");
    }

    /// A loop that lies wholly past the end can never repeat, so it is dropped.
    #[test]
    fn a_loop_that_starts_past_the_end_is_dropped() {
        let mut l = loop_of(70_000.0, 90_000.0);
        assert!(l.fit(60_000.0));
        assert!(!l.active());
    }

    /// While the player is paused the loop leaves the song where the person put it.
    #[test]
    fn a_paused_player_does_not_jump() {
        let l = loop_of(10_000.0, 30_000.0);
        assert_eq!(l.wrap_at(40_000.0, false), None);
        assert_eq!(l.wrap_at(40_000.0, true), Some(10_000.0));
    }

    /// A position Spotify cannot report reads as the start, and never as a loop of its own.
    #[test]
    fn a_position_that_is_not_a_number_still_marks_the_start() {
        let mut l = AbLoop::default();
        l.set_a(f64::NAN);
        assert_eq!(l.a, Some(0.0));
        assert!(l.set_b(f64::INFINITY).is_err(), "an endless B is refused");
        assert!(!l.active());
    }

    /// A song that is already over changes nothing, and a single mark still shows on the bar.
    #[test]
    fn a_single_mark_shows_where_the_part_will_start() {
        let mut l = AbLoop::default();
        l.set_a(30_000.0);
        assert_eq!(l.fractions(120_000.0), Some((0.25, 0.25)));
        assert!(!l.fit(0.0), "a song without a length says nothing");
        assert_eq!(l.a, Some(30_000.0));
    }
}
