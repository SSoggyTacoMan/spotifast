//! What a trackpad does beyond scrolling: the two-finger swipe for back and
//! forward, and the light haptic tick at the end of a slider.
//!
//! The decisions are plain functions so they can be tested anywhere; only
//! [`swipe_between_pages`] and [`tick`] talk to macOS.

use egui::Vec2;

/// Sideways travel, in points, past which lifting the fingers changes page.
pub const SWIPE_DISTANCE: f32 = 120.0;
/// Travel after which a gesture is settled as a swipe or a scroll.
const SETTLE_DISTANCE: f32 = 10.0;
/// How many times further sideways than up or down a swipe has to go.
const SIDEWAYS: f32 = 2.0;
/// Travel is not counted far past the point of no return, so that swiping
/// the other way backs out at once.
const TRAVEL_LIMIT: f32 = SWIPE_DISTANCE * 1.25;

/// Where a finished swipe goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Back,
    Forward,
}

/// The swipe under the fingers, if the scroll they are making can be one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swipe(Option<Tracked>);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Tracked {
    travel: Vec2,
    settled: bool,
    back: bool,
    forward: bool,
}

impl Tracked {
    fn add(&mut self, delta: Vec2) {
        self.travel += delta;
        let across = self.travel.x.abs();
        if across > TRAVEL_LIMIT {
            // Both axes, so that the direction of the swipe is kept.
            self.travel *= TRAVEL_LIMIT / across;
        }
    }

    fn sideways(&self) -> bool {
        self.travel.x.abs() > SIDEWAYS * self.travel.y.abs()
    }

    /// Where lifting now would lead, and how far along the way the fingers
    /// are, from 0 to 1.
    fn heading(&self) -> Option<(Step, f32)> {
        if !self.settled || !self.sideways() {
            return None;
        }
        // Fingers moving right pull the page before this one into view.
        let (step, possible) = if self.travel.x > 0.0 {
            (Step::Back, self.back)
        } else {
            (Step::Forward, self.forward)
        };
        possible.then(|| (step, (self.travel.x.abs() / SWIPE_DISTANCE).min(1.0)))
    }
}

impl Swipe {
    /// The fingers touched down. `back` and `forward` say which ways this
    /// gesture may go: neither over something that scrolls sideways itself,
    /// or with no such page in the history.
    pub fn start(&mut self, back: bool, forward: bool, delta: Vec2) {
        self.0 = (back || forward).then_some(Tracked {
            travel: Vec2::ZERO,
            settled: false,
            back,
            forward,
        });
        self.moved(delta);
    }

    /// The fingers moved. A gesture that sets off up, down or aslant is a
    /// scroll for as long as it lasts.
    pub fn moved(&mut self, delta: Vec2) {
        let Some(tracked) = &mut self.0 else {
            return;
        };
        tracked.add(delta);
        if !tracked.settled && tracked.travel.length() >= SETTLE_DISTANCE {
            if tracked.sideways() {
                tracked.settled = true;
            } else {
                self.0 = None;
            }
        }
    }

    /// The fingers left. Answers once per gesture.
    pub fn lift(&mut self, delta: Vec2) -> Option<Step> {
        self.moved(delta);
        let (step, progress) = self.0.take()?.heading()?;
        (progress >= 1.0).then_some(step)
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }

    /// What to show while the fingers are down.
    pub fn shown(&self) -> Option<(Step, f32)> {
        self.0.as_ref().and_then(Tracked::heading)
    }
}

/// Whether a seek bar dragged from `before` to `after` (fractions of the
/// song) has just arrived at either end.
pub fn seek_end_reached(before: f32, after: f32) -> bool {
    (after <= 0.0 && before > 0.0) || (after >= 1.0 && before < 1.0)
}

/// Whether the volume going from `before` to `after` percent has just
/// arrived at silence or at full.
pub fn volume_limit_reached(before: u8, after: u8) -> bool {
    (after == 0 && before > 0) || (after >= 100 && before < 100)
}

/// macOS's "Swipe between pages" setting. Elsewhere there is nothing to ask:
/// no other system reports a trackpad's fingers to us.
pub fn swipe_between_pages() -> bool {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        objc2_app_kit::NSEvent::isSwipeTrackingFromScrollEventsEnabled()
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    {
        true
    }
}

/// One light tap under the finger, as macOS gives when something snaps into
/// line. Nothing happens on other systems, or with no Force Touch trackpad.
pub fn tick() {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        use objc2_app_kit::{
            NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
            NSHapticFeedbackPerformer as _,
        };
        NSHapticFeedbackManager::defaultPerformer().performFeedbackPattern_performanceTime(
            NSHapticFeedbackPattern::Alignment,
            NSHapticFeedbackPerformanceTime::Now,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    fn swipe(moves: &[Vec2]) -> (Swipe, Option<Step>) {
        let mut swipe = Swipe::default();
        swipe.start(true, true, Vec2::ZERO);
        for delta in moves {
            swipe.moved(*delta);
        }
        let shown = swipe;
        (shown, swipe.lift(Vec2::ZERO))
    }

    #[test]
    fn fingers_right_go_back_and_left_go_forward() {
        assert_eq!(swipe(&[vec2(60.0, 4.0); 3]).1, Some(Step::Back));
        assert_eq!(swipe(&[vec2(-60.0, -4.0); 3]).1, Some(Step::Forward));
    }

    #[test]
    fn a_short_swipe_shows_the_way_but_goes_nowhere() {
        let (shown, step) = swipe(&[vec2(60.0, 0.0)]);
        assert_eq!(shown.shown(), Some((Step::Back, 0.5)));
        assert_eq!(step, None);
    }

    #[test]
    fn swiping_the_other_way_backs_out() {
        let (shown, step) = swipe(&[vec2(900.0, 0.0), vec2(-100.0, 0.0)]);
        assert_eq!(shown.shown().map(|(step, _)| step), Some(Step::Back));
        assert_eq!(step, None);
    }

    #[test]
    fn a_mostly_vertical_scroll_never_swipes() {
        // Up and down from the start, however far it later drifts across.
        let (shown, step) = swipe(&[vec2(5.0, 30.0), vec2(500.0, 0.0)]);
        assert_eq!((shown.shown(), step), (None, None));
        // Aslant.
        assert_eq!(swipe(&[vec2(100.0, 80.0); 3]).1, None);
        // Across first, then turning down.
        assert_eq!(swipe(&[vec2(150.0, 0.0), vec2(0.0, 150.0)]).1, None);
    }

    #[test]
    fn a_long_swipe_may_drift_as_much_as_a_short_one() {
        assert_eq!(swipe(&[vec2(600.0, 100.0)]).1, Some(Step::Back));
    }

    #[test]
    fn a_gesture_swipes_only_once() {
        let mut swipe = Swipe::default();
        swipe.start(true, true, vec2(200.0, 0.0));
        assert_eq!(swipe.lift(Vec2::ZERO), Some(Step::Back));
        swipe.moved(vec2(200.0, 0.0));
        assert_eq!(swipe.lift(vec2(200.0, 0.0)), None);
    }

    #[test]
    fn travel_without_fingers_down_is_ignored() {
        let mut swipe = Swipe::default();
        swipe.moved(vec2(300.0, 0.0));
        assert_eq!(swipe.shown(), None);
        assert_eq!(swipe.lift(Vec2::ZERO), None);
    }

    #[test]
    fn a_gesture_goes_only_where_it_may() {
        let mut swipe = Swipe::default();
        swipe.start(false, false, vec2(300.0, 0.0));
        assert_eq!(swipe.lift(Vec2::ZERO), None);
        swipe.start(false, true, vec2(300.0, 0.0));
        assert_eq!(swipe.shown(), None);
        assert_eq!(swipe.lift(Vec2::ZERO), None);
    }

    #[test]
    fn a_slider_ticks_once_per_arrival() {
        assert!(seek_end_reached(0.4, 1.0));
        assert!(seek_end_reached(0.4, 0.0));
        assert!(!seek_end_reached(1.0, 1.0));
        assert!(!seek_end_reached(0.0, 0.0));
        assert!(!seek_end_reached(1.0, 0.5));
        assert!(!seek_end_reached(0.4, 0.6));

        assert!(volume_limit_reached(95, 100));
        assert!(volume_limit_reached(5, 0));
        assert!(!volume_limit_reached(100, 100));
        assert!(!volume_limit_reached(0, 0));
        assert!(!volume_limit_reached(100, 95));
        assert!(!volume_limit_reached(40, 60));
    }
}
