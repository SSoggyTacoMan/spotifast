//! The lyric playhead: a clock that runs on frame time and is steered by the
//! player's position rather than set by it.
//!
//! Between reports the player's position is extrapolated, so it moves at the
//! song's pace. Each new report steps it, though: a librespot event a few
//! milliseconds off, or a Web API poll for a remote device that arrived late,
//! and the step is as often backwards as forwards. Drawn directly, every step
//! is a visible hitch in the word wipe and the glow.
//!
//! So the words follow their own clock. It advances by the frame's elapsed
//! time and closes any gap to the reported position by running up to
//! [`MAX_RATE`] faster or down to [`MIN_RATE`] slower, which never runs it
//! backwards. Only a gap too large to be report jitter, a pause, or the start
//! of a new run moves it in one step, and those are the moves the scroll
//! policy already treats as a seek.
//!
//! The idea comes from BitChord's `LyricClock`.

/// A gap this large is a seek, a skip or a stall, not report jitter: jump.
/// Below the scroll policy's one-second seek rule, so a jump the clock makes
/// in one step is not mistaken for a line change to glide through.
const SNAP_MS: f64 = 700.0;
/// How long, roughly, the clock takes to close a small gap.
const CORRECTION_MS: f64 = 250.0;
/// The slowest the words run while the song is ahead of them.
const MIN_RATE: f64 = 0.5;
/// The fastest the words run while they are behind the song.
const MAX_RATE: f64 = 1.5;
/// A frame longer than this was a stall; it counts as this long.
const MAX_FRAME_MS: f64 = 250.0;
/// How long a tapped line holds the clock while the player catches up
/// before the reports take over again whatever they say.
const HOLD_S: f64 = 2.5;

#[derive(Debug, Default)]
pub struct Clock {
    /// Where the words are drawn, in song milliseconds.
    shown: f64,
    /// The frame time of the last call, in seconds.
    last_now: Option<f64>,
    /// A seek the words have already made, waiting for the player: the song
    /// time sought and the frame time it was asked at.
    held: Option<(f64, f64)>,
}

impl Clock {
    /// Moves the words to `to` (song milliseconds, offset included) at once,
    /// as a tapped line seeks there, and keeps them running from it until
    /// the player's reports arrive there too. Without it the words would
    /// run on from the old position until the seek lands, then jump.
    pub fn hold(&mut self, to: f64, now_s: f64) {
        self.held = Some((to, now_s));
        self.shown = to;
        self.last_now = Some(now_s);
    }

    /// Advances the clock to `now_s` (frame time in seconds) and returns the
    /// song time to draw at. `reported` is the player's position for this
    /// frame, offset included.
    pub fn frame(&mut self, reported: f64, now_s: f64, playing: bool) -> f64 {
        if let Some((to, since)) = self.held {
            let expected = if playing {
                to + (now_s - since).max(0.0) * 1000.0
            } else {
                to
            };
            if (reported - expected).abs() > SNAP_MS && now_s - since < HOLD_S {
                self.shown = expected;
                self.last_now = Some(now_s);
                return self.shown;
            }
            // The player has caught up, or gave up: steer by it again from
            // where the words are.
            self.held = None;
        }
        let last = self.last_now.replace(now_s);
        let Some(last) = last.filter(|_| playing) else {
            // First frame, or paused: the reading is exact and not moving.
            self.shown = reported;
            return self.shown;
        };
        let dt = ((now_s - last) * 1000.0).clamp(0.0, MAX_FRAME_MS);
        let error = reported - (self.shown + dt);
        if error.abs() > SNAP_MS {
            self.shown = reported;
            return self.shown;
        }
        let correction = if dt > 0.0 {
            error * (dt / (dt + CORRECTION_MS))
        } else {
            0.0
        };
        self.shown += (dt + correction).clamp(dt * MIN_RATE, dt * MAX_RATE);
        self.shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tapped line moves the words at once and keeps them there, running,
    /// while the player still reports the old place; once the player gets
    /// there the clock carries on without a step.
    #[test]
    fn a_tapped_line_holds_until_the_player_arrives() {
        let mut clock = Clock::default();
        clock.frame(10_000.0, 0.0, true);
        clock.hold(60_000.0, 0.1);
        let held = clock.frame(10_100.0, 0.2, true);
        assert!((held - 60_100.0).abs() < 1.0, "{held}");
        let arrived = clock.frame(60_250.0, 0.35, true);
        assert!((arrived - 60_250.0).abs() < 50.0, "{arrived}");
        assert!(clock.held.is_none());
    }

    /// A seek that never lands lets go after a while.
    #[test]
    fn a_hold_lets_go_when_the_player_never_arrives() {
        let mut clock = Clock::default();
        clock.frame(10_000.0, 0.0, true);
        clock.hold(60_000.0, 0.0);
        let shown = clock.frame(12_600.0, HOLD_S + 0.1, true);
        assert_eq!(shown, 12_600.0);
    }

    const FRAME: f64 = 1.0 / 60.0;

    /// Runs `frames` frames from `start_s`, the player reporting `report(t)`
    /// at frame time `t`, and returns every drawn time.
    fn run(
        clock: &mut Clock,
        start_s: f64,
        frames: usize,
        report: impl Fn(f64) -> f64,
    ) -> Vec<f64> {
        (0..frames)
            .map(|i| {
                let t = start_s + i as f64 * FRAME;
                clock.frame(report(t), t, true)
            })
            .collect()
    }

    #[test]
    fn follows_a_steady_report_exactly() {
        let mut clock = Clock::default();
        let shown = run(&mut clock, 0.0, 120, |t| 10_000.0 + t * 1000.0);
        let last = *shown.last().expect("frames");
        assert!((last - (10_000.0 + 119.0 * FRAME * 1000.0)).abs() < 1e-6);
    }

    #[test]
    fn a_report_that_steps_back_never_moves_the_words_back() {
        let mut clock = Clock::default();
        // The song is reported 120 ms behind from one second in, as a late
        // poll would.
        let shown = run(&mut clock, 0.0, 180, |t| {
            let at = t * 1000.0;
            if t >= 1.0 { at - 120.0 } else { at }
        });
        assert!(shown.windows(2).all(|w| w[1] >= w[0]), "monotonic");
        // And it settles onto the new report within half a second or so.
        let last_t = 179.0 * FRAME;
        assert!((shown[179] - (last_t * 1000.0 - 120.0)).abs() < 5.0);
    }

    #[test]
    fn a_report_that_steps_ahead_is_caught_up_without_a_jump() {
        let mut clock = Clock::default();
        let shown = run(&mut clock, 0.0, 120, |t| {
            let at = t * 1000.0;
            if t >= 0.5 { at + 150.0 } else { at }
        });
        let biggest = shown.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max);
        assert!(
            biggest <= FRAME * 1000.0 * MAX_RATE + 1e-9,
            "no step past the rate limit"
        );
        assert!((shown[119] - (119.0 * FRAME * 1000.0 + 150.0)).abs() < 5.0);
    }

    #[test]
    fn a_seek_jumps_at_once_either_way() {
        let mut clock = Clock::default();
        run(&mut clock, 0.0, 10, |t| 60_000.0 + t * 1000.0);
        let t = 10.0 * FRAME;
        assert_eq!(clock.frame(5_000.0, t, true), 5_000.0);
        let t = t + FRAME;
        assert_eq!(clock.frame(90_000.0, t, true), 90_000.0);
    }

    #[test]
    fn a_negative_offset_hold_never_jumps_back() {
        // A -1.5 s offset: the report is negative for the first 1.5 s, and
        // the stage clamps what the clock returns to zero.
        let mut clock = Clock::default();
        let shown = run(&mut clock, 0.0, 180, |t| t * 1000.0 - 1_500.0);
        let drawn: Vec<f64> = shown.iter().map(|time| time.max(0.0)).collect();
        assert!(
            drawn.windows(2).all(|pair| pair[1] >= pair[0]),
            "the drawn time only moves forward"
        );
        assert!(
            drawn[..85].iter().all(|&time| time == 0.0),
            "held at the start"
        );
        assert!((shown[179] - (179.0 * FRAME * 1000.0 - 1_500.0)).abs() < 1e-6);
    }

    #[test]
    fn paused_shows_the_report_as_is() {
        let mut clock = Clock::default();
        run(&mut clock, 0.0, 30, |t| t * 1000.0);
        assert_eq!(clock.frame(400.0, 1.0, false), 400.0);
        assert_eq!(clock.frame(400.0, 2.0, false), 400.0);
        // Resuming runs one frame on from the report, not from the time the
        // song spent paused.
        let resumed = clock.frame(400.0 + FRAME * 1000.0, 2.0 + FRAME, true);
        assert!((resumed - (400.0 + FRAME * 1000.0)).abs() < 1e-6);
    }

    #[test]
    fn a_stalled_frame_does_not_run_the_words_ahead() {
        let mut clock = Clock::default();
        run(&mut clock, 0.0, 10, |t| t * 1000.0);
        // Two seconds without a frame: the report has moved on, so snap to it
        // rather than run the clock two seconds from a stale base.
        let t = 9.0 * FRAME + 2.0;
        assert!((clock.frame(t * 1000.0, t, true) - t * 1000.0).abs() < 1e-6);
    }
}
