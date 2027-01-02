//! What a trackpad does beyond scrolling: the two-finger swipe for back and
//! forward, the light haptic tick at the end of a slider, and whether a page
//! pulled past its end gives and springs back.
//!
//! egui's scroll areas do that bounce themselves, resistance and spring
//! included (`egui::style::KineticScrollStyle::rubber_band`). What is here
//! decides when they may.
//!
//! The decisions are plain functions so they can be tested anywhere; only
//! [`swipe_between_pages`], [`tick`] and `elastic_scrolling` talk to macOS.

use egui::{Event, MouseWheelSource, TouchPhase, Vec2};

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

/// Whether scroll areas may bounce at their ends, with `reduced` motion or
/// not. On a Mac that is the trackpad's bounce, which follows the system.
/// Elsewhere egui bounces only under a finger on a touch screen, and keeps
/// doing so.
pub fn bounces(reduced: bool) -> bool {
    bounces_on(cfg!(target_os = "macos"), reduced, elastic_scrolling())
}

fn bounces_on(mac: bool, reduced: bool, elastic: bool) -> bool {
    !mac || (elastic && !reduced)
}

/// macOS's own switch for the bounce. It has no place in System Settings, but
/// `defaults write -g NSScrollViewRubberbanding -bool false` turns it off,
/// and browsers read it too.
fn elastic_scrolling() -> bool {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        use objc2_foundation::{NSUserDefaults, ns_string};
        let defaults = NSUserDefaults::standardUserDefaults();
        let key = ns_string!("NSScrollViewRubberbanding");
        defaults.objectForKey(key).is_none() || defaults.boolForKey(key)
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    {
        true
    }
}

/// Whether fingers are scrolling, to tell a trackpad from a mouse.
///
/// egui takes everything macOS reports in exact points for a trackpad. Some
/// mice scroll in points too, but never say that fingers touched down or
/// left: a page they pulled past its end would hang there, as if fingers were
/// still holding it.
#[derive(Debug, Default)]
pub struct Fingers {
    down: bool,
}

impl Fingers {
    /// Marks scrolling in `events` that no fingers began as a mouse wheel's,
    /// which stops dead at the end of a page.
    pub fn label(&mut self, events: &mut [Event]) {
        for event in events {
            let Event::MouseWheel { phase, source, .. } = event else {
                continue;
            };
            if *source != MouseWheelSource::Trackpad {
                continue;
            }
            match phase {
                TouchPhase::Start => self.down = true,
                TouchPhase::Move if self.down => {}
                TouchPhase::Move => *source = MouseWheelSource::Wheel,
                TouchPhase::End | TouchPhase::Cancel => self.down = false,
            }
        }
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

/// The bounce at the end of a page, through egui's own scroll area with the
/// app's style: what the app relies on egui for, and where it says no.
#[cfg(test)]
mod bounce_tests {
    use super::*;
    use egui::{MouseWheelUnit, Rect, ViewportId, pos2, vec2};
    use std::time::Duration;

    const VIEW: Vec2 = vec2(400.0, 300.0);
    const LONG: f32 = 2000.0;
    /// As far as egui lets a trackpad pull a page.
    const MOST: f32 = VIEW.y / 3.0;
    /// The content's size is measured where it is drawn, so the end of a page
    /// is only as exact as that.
    const CLOSE: f32 = 0.05;

    struct Page {
        ctx: egui::Context,
        fingers: Fingers,
        time: f64,
        height: f32,
        /// How far down the page is scrolled: below 0 or past `end` while it
        /// is pulled past its top or bottom.
        offset: f32,
        end: f32,
        /// When egui wants to draw again.
        next: Duration,
    }

    impl Page {
        fn new(height: f32, bounces: bool) -> Self {
            let ctx = egui::Context::default();
            ctx.all_styles_mut(|style| style.spacing.scroll.kinetic.rubber_band = bounces);
            let mut page = Self {
                ctx,
                fingers: Fingers::default(),
                time: 0.0,
                height,
                offset: 0.0,
                end: 0.0,
                next: Duration::ZERO,
            };
            page.frame(vec![Event::PointerMoved(pos2(200.0, 150.0))]);
            page.rest();
            page
        }

        fn frame(&mut self, mut events: Vec<Event>) {
            self.fingers.label(&mut events);
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), VIEW)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let (height, mut offset, mut end) = (self.height, 0.0, 0.0);
            let mut output = self.ctx.run_ui(input, |ui| {
                // As the views with a palette of their own do.
                crate::theme::apply_local(ui, &crate::theme::Palette::dark());
                let area = egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| ui.allocate_space(vec2(100.0, height)));
                offset = area.state.unclamped_offset().y;
                end = (area.content_size.y - area.inner_rect.height()).max(0.0);
            });
            output.textures_delta.clear();
            (self.offset, self.end) = (offset, end);
            self.next = output.viewport_output[&ViewportId::ROOT].repaint_delay;
        }

        /// Draws frames until egui asks for no more.
        fn rest(&mut self) {
            for _ in 0..600 {
                if self.next == Duration::MAX {
                    return;
                }
                self.frame(Vec::new());
            }
            panic!("still asking for frames, at {}", self.offset);
        }

        /// One scroll event, `down` points towards the end of the page.
        fn scroll(&mut self, source: MouseWheelSource, phase: TouchPhase, down: f32) {
            self.frame(vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0.0, -down),
                phase,
                source,
                modifiers: egui::Modifiers::NONE,
            }]);
        }

        /// Two fingers moving `down` and lifting, with no momentum after.
        fn drag(&mut self, down: f32) {
            use MouseWheelSource::Trackpad;
            self.scroll(Trackpad, TouchPhase::Start, 0.0);
            self.scroll(Trackpad, TouchPhase::Move, down);
            self.scroll(Trackpad, TouchPhase::End, 0.0);
            self.rest();
        }

        /// How far past either end the page is, whichever it is.
        fn past(&self) -> f32 {
            let past = (-self.offset).max(self.offset - self.end);
            if past < CLOSE { 0.0 } else { past }
        }

        #[track_caller]
        fn assert_at(&self, offset: f32) {
            assert!(
                (self.offset - offset).abs() < CLOSE,
                "at {}, not {offset}",
                self.offset
            );
        }
    }

    #[test]
    fn a_page_pulled_past_its_end_resists_and_springs_back() {
        use MouseWheelSource::Trackpad;
        for direction in [-1.0, 1.0] {
            let mut page = Page::new(LONG, true);
            assert!(page.end > 1000.0);
            if direction > 0.0 {
                page.drag(page.end);
                page.assert_at(page.end);
            }
            page.scroll(Trackpad, TouchPhase::Start, 0.0);
            let (mut past, mut step) = (0.0, f32::INFINITY);
            for _ in 0..12 {
                page.scroll(Trackpad, TouchPhase::Move, 40.0 * direction);
                let given = page.past() - past;
                assert!(given > 0.0 && given < step, "{given} after {step}");
                assert!(given < 40.0 / 2.0, "follows the fingers only part way");
                (past, step) = (page.past(), given);
            }
            assert!(past > 20.0 && past < MOST, "{past}");

            // Resting fingers hold it there.
            for _ in 0..20 {
                page.frame(Vec::new());
            }
            assert!((page.past() - past).abs() < CLOSE, "{}", page.past());

            // Lifting lets go: straight back to the edge, and then nothing.
            page.scroll(Trackpad, TouchPhase::End, 0.0);
            let mut frames = 0;
            while page.past() > 0.0 {
                assert!(page.past() < past + CLOSE, "{} after {past}", page.past());
                past = page.past();
                page.frame(Vec::new());
                frames += 1;
                assert!(frames < 90, "still {past} past the end");
            }
            let edge = if direction > 0.0 { page.end } else { 0.0 };
            page.assert_at(edge);
            page.rest();
            page.assert_at(edge);
            assert_eq!(page.next, Duration::MAX, "nothing left to draw");
        }
    }

    #[test]
    fn momentum_bounces_once() {
        use MouseWheelSource::Momentum;
        let mut page = Page::new(LONG, true);
        page.drag(200.0);
        page.assert_at(200.0);
        page.scroll(Momentum, TouchPhase::Start, 0.0);
        let (mut bounces, mut furthest, mut outside) = (0, 0.0_f32, false);
        for _ in 0..90 {
            page.scroll(Momentum, TouchPhase::Move, -30.0);
            furthest = furthest.max(page.past());
            bounces += usize::from(page.past() > 0.0 && !outside);
            outside = page.past() > 0.0;
        }
        assert_eq!(bounces, 1);
        assert!(furthest > 1.0 && furthest <= MOST, "{furthest}");
        page.scroll(Momentum, TouchPhase::End, 0.0);
        page.rest();
        page.assert_at(0.0);
    }

    /// A wheel in lines, one in points, and whatever Windows and Linux
    /// report, touchpads included: none of them leaves the page.
    #[test]
    fn a_mouse_wheel_stops_dead() {
        use MouseWheelSource::{Trackpad, Unknown, Wheel};
        // `Trackpad` without a start is the mouse that scrolls in points.
        for source in [Wheel, Trackpad, Unknown] {
            let mut page = Page::new(LONG, true);
            if source == Unknown {
                page.scroll(source, TouchPhase::Start, 0.0);
            }
            for down in [-300.0, -5.0, 3000.0, 5.0] {
                for _ in 0..12 {
                    page.scroll(source, TouchPhase::Move, down);
                    assert_eq!(page.past(), 0.0, "{source:?}");
                }
            }
            page.rest();
            page.assert_at(page.end);
        }
    }

    #[test]
    fn without_the_bounce_a_trackpad_stops_dead_too() {
        use MouseWheelSource::{Momentum, Trackpad};
        let mut page = Page::new(LONG, false);
        for source in [Trackpad, Momentum] {
            page.scroll(source, TouchPhase::Start, 0.0);
            for _ in 0..12 {
                page.scroll(source, TouchPhase::Move, -40.0);
                assert_eq!(page.offset, 0.0, "{source:?}");
            }
            page.scroll(source, TouchPhase::End, 0.0);
        }
        page.drag(100.0);
        // It still scrolls.
        page.assert_at(100.0);
    }

    #[test]
    fn a_page_that_fits_stays_put() {
        use MouseWheelSource::Trackpad;
        let mut page = Page::new(100.0, true);
        page.scroll(Trackpad, TouchPhase::Start, 0.0);
        page.scroll(Trackpad, TouchPhase::Move, -80.0);
        assert_eq!(page.offset, 0.0);
    }

    #[test]
    fn the_bounce_follows_the_system_on_a_mac_only() {
        assert!(bounces_on(true, false, true));
        assert!(!bounces_on(true, true, true));
        assert!(!bounces_on(true, false, false));
        for (reduced, elastic) in [(false, true), (true, true), (true, false)] {
            assert!(bounces_on(false, reduced, elastic), "egui's own default");
        }
    }

    #[test]
    fn only_scrolling_that_fingers_began_is_a_trackpads() {
        use MouseWheelSource::{Momentum, Trackpad, Wheel};
        let event = |phase, source| Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: vec2(0.0, 1.0),
            phase,
            source,
            modifiers: egui::Modifiers::NONE,
        };
        let mut events = vec![
            event(TouchPhase::Move, Trackpad),
            event(TouchPhase::Start, Trackpad),
            event(TouchPhase::Move, Trackpad),
            event(TouchPhase::End, Trackpad),
            event(TouchPhase::Start, Momentum),
            event(TouchPhase::Move, Momentum),
            event(TouchPhase::End, Momentum),
            event(TouchPhase::Move, Trackpad),
        ];
        Fingers::default().label(&mut events);
        let sources: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                Event::MouseWheel { source, .. } => Some(*source),
                _ => None,
            })
            .collect();
        assert_eq!(
            sources,
            [
                Wheel, Trackpad, Trackpad, Trackpad, Momentum, Momentum, Momentum, Wheel
            ]
        );
    }
}
