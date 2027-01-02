//! Whether the desktop asks for less motion: Windows' "Animation effects",
//! macOS's "Reduce motion" and GNOME's "Animations". When it does, the
//! interface shows where each animation ends at once: egui's own easing and
//! scrolling to a place, the bounce at the end of a page, the reveal of a new
//! theme, the fades that follow the song, the lyrics, and rows making room for
//! a drag.
//!
//! The interface's own movement is here too: [`spring`], with one [`Feel`]
//! each for controls, panels and pages. The lyrics have springs of their own,
//! Spicy Lyrics' (`ui::lyrics::motion`).

use std::time::{Duration, Instant};

/// How long an answer is trusted before the system is asked again.
const RECHECK: Duration = Duration::from_secs(1);

/// egui's easing time for hover, expansion and similar state changes.
pub const ANIMATION_TIME: f32 = 0.12;

/// The system's preference, asked at most once a second.
#[derive(Default)]
pub struct Motion {
    reduced: bool,
    checked: Option<Instant>,
    /// What the Linux desktop portal said at the last check.
    desktop: Option<bool>,
    /// A test's own answer, whatever the machine it runs on asks for.
    #[cfg(test)]
    pinned: Option<bool>,
}

impl Motion {
    /// Whether less motion is asked for, as of the last check.
    pub fn reduced(&self) -> bool {
        self.reduced
    }

    /// Asks the system again when the last answer is a second old, and
    /// answers whether the preference changed. `desktop_animations` is what
    /// the Linux desktop portal last said about animations, if anything.
    /// The portal wakes the app when that changes, and nothing asks again
    /// a second later, so a new answer from it applies at once.
    pub fn refresh(&mut self, now: Instant, desktop_animations: Option<bool>) -> bool {
        if desktop_animations == self.desktop
            && self
                .checked
                .is_some_and(|checked| now.duration_since(checked) < RECHECK)
        {
            return false;
        }
        self.checked = Some(now);
        self.desktop = desktop_animations;
        #[cfg(test)]
        if let Some(pinned) = self.pinned {
            return self.set(pinned);
        }
        self.set(system_reduced(desktop_animations))
    }

    /// Answers `reduced` from the next check on, for a test that needs one
    /// preference: CI's Windows and macOS machines ask for less motion.
    #[cfg(test)]
    pub fn pin(&mut self, reduced: bool) {
        self.pinned = Some(reduced);
        self.checked = None;
    }

    /// Takes `reduced` as the preference, and answers whether it changed.
    pub fn set(&mut self, reduced: bool) -> bool {
        let changed = self.reduced != reduced;
        self.reduced = reduced;
        changed
    }
}

/// Sets egui's easing, scrolling and bounce at the end of a page for
/// `reduced`, none when less motion is asked for, and keeps it for the views'
/// own animations to read.
pub fn apply(ctx: &egui::Context, reduced: bool) {
    let time = if reduced { 0.0 } else { ANIMATION_TIME };
    let scroll = if reduced {
        egui::style::ScrollAnimation::none()
    } else {
        egui::style::ScrollAnimation::default()
    };
    let bounce = crate::trackpad::bounces(reduced);
    ctx.all_styles_mut(|style| {
        style.animation_time = time;
        style.scroll_animation = scroll;
        style.spacing.scroll.kinetic.rubber_band = bounce;
    });
    ctx.data_mut(|data| data.insert_temp(reduced_id(), reduced));
}

/// How quickly a [`spring`] moves. All three are critically damped: they
/// settle as fast as they can without going past where they are headed, so a
/// width never grows past its place and back, and text never reflows twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feel {
    /// Controls under the pointer: hover, press, a button turning on. All but
    /// there in 0.2 s.
    Snappy,
    /// Panels and the sidebar, in about 0.3 s.
    Smooth,
    /// A page arriving, in about 0.3 s with a long, soft end.
    Gentle,
}

impl Feel {
    /// The spring's angular frequency, per second.
    const fn rate(self) -> f32 {
        match self {
            Self::Snappy => 36.0,
            Self::Smooth => 24.0,
            Self::Gentle => 16.0,
        }
    }
}

/// How near its end a spring rests: under half a point of the widest panel,
/// and under one step of an 8-bit colour.
const AT_REST: f32 = 0.001;

/// What the frame that turns a resting spring already shows of the movement,
/// in seconds, so a click answers in its own frame. The same at every frame
/// rate, unlike egui's predicted frame time.
const LEAD: f32 = 1.0 / 60.0;

/// One movement between 0 and 1, kept between frames.
#[derive(Clone, Copy, Debug)]
struct Spring {
    value: f32,
    /// Per second.
    velocity: f32,
    target: f32,
    /// egui's time when it was last moved.
    at: f64,
}

impl Spring {
    fn resting(target: f32, now: f64) -> Self {
        Self {
            value: target,
            velocity: 0.0,
            target,
            at: now,
        }
    }

    /// At 0 on its way to 1, as [`restart`] has it.
    fn setting_off(feel: Feel, now: f64) -> Self {
        Self {
            value: 0.0,
            velocity: feel.rate(),
            target: 1.0,
            at: now,
        }
    }

    fn moving(&self) -> bool {
        self.value != self.target || self.velocity != 0.0
    }

    /// Moves to `now`, then heads for `target`. The time since the last frame
    /// belongs to the target it had then; a spring at rest has no such time,
    /// however long the window slept.
    fn follow(&mut self, target: f32, feel: Feel, now: f64) {
        if self.moving() {
            self.advance(feel, (now - self.at).max(0.0) as f32);
            self.target = target;
        } else if self.target != target {
            self.target = target;
            self.advance(feel, LEAD);
        }
        self.at = now;
    }

    /// Solves the spring exactly `seconds` on, so the frames in between do not
    /// change where it is, and a long gap only finds it arrived.
    fn advance(&mut self, feel: Feel, seconds: f32) {
        // Asked again in the same frame, it answers the same.
        if seconds <= 0.0 {
            return;
        }
        let rate = feel.rate();
        let from = self.value - self.target;
        let slope = self.velocity + rate * from;
        let decay = (-rate * seconds).exp();
        let reach = from + slope * seconds;
        let left = reach * decay;
        let velocity = (slope - rate * reach) * decay;
        if left.abs() < AT_REST && velocity.abs() < 2.0 * rate * AT_REST {
            self.value = self.target;
            self.velocity = 0.0;
        } else {
            // It stays between its ends by itself; this is for rounding.
            self.value = (self.target + left).clamp(0.0, 1.0);
            self.velocity = velocity;
        }
    }
}

fn springs_id() -> egui::Id {
    egui::Id::unique("rustispot-springs")
}

/// Changes the spring `id`, which starts at rest at `target`, and answers
/// where it is. Asks for the next frame only while it moves. `still` and
/// reduced motion put it at `target`.
fn with_spring(
    ctx: &egui::Context,
    id: egui::Id,
    target: f32,
    still: bool,
    change: impl FnOnce(&mut Spring, f64),
) -> f32 {
    let now = ctx.input(|input| input.time);
    let spring = ctx.data_mut(|data| {
        let still = still || data.get_temp(reduced_id()).unwrap_or(false);
        let springs = data.get_temp_mut_or_default::<egui::IdMap<Spring>>(springs_id());
        let spring = springs
            .entry(id)
            .or_insert_with(|| Spring::resting(target, now));
        if still {
            *spring = Spring::resting(target, now);
        } else {
            change(spring, now);
        }
        *spring
    });
    if spring.moving() {
        ctx.request_repaint();
    }
    spring.value
}

/// How far `id` is on its way to `on`, from 0 to 1. It keeps its speed, so
/// turned round half way it carries on from where it is. Seen for the first
/// time it is already there; under reduced motion it always is.
pub fn spring(ctx: &egui::Context, id: egui::Id, on: bool, feel: Feel) -> f32 {
    let target = f32::from(on);
    with_spring(ctx, id, target, false, |spring, now| {
        spring.follow(target, feel, now);
    })
}

/// Puts the [`spring`] `id` where `on` ends, without moving there.
pub fn snap(ctx: &egui::Context, id: egui::Id, on: bool) {
    with_spring(ctx, id, f32::from(on), true, |_, _| {});
}

/// Starts the [`spring`] `id` over from 0 towards 1, for something new in the
/// same place. It sets off at the most speed that still does not overshoot,
/// so what arrives answers at once and only its end is slow.
pub fn restart(ctx: &egui::Context, id: egui::Id, feel: Feel) {
    with_spring(ctx, id, 1.0, false, |spring, now| {
        *spring = Spring::setting_off(feel, now);
    });
}

/// Where a [`restart`]ed spring is `elapsed` seconds on, for a movement whose
/// caller keeps the time: still at 0 before it sets off.
pub fn arrived(elapsed: f32, feel: Feel) -> f32 {
    let mut spring = Spring::setting_off(feel, 0.0);
    spring.advance(feel, elapsed);
    spring.value
}

/// How far `on` has faded in for the control `id`, 0 to 1: under a pointer, a
/// highlight comes and goes rather than flicking. At once under reduced
/// motion.
pub fn fade(ui: &egui::Ui, id: egui::Id, on: bool) -> f32 {
    let target = f32::from(on);
    let still = ui.style().animation_time <= 0.0;
    with_spring(ui.ctx(), id.with("fade"), target, still, |spring, now| {
        spring.follow(target, Feel::Snappy, now);
    })
}

/// `from` on its way to `to`, for fills that may be see-through.
pub fn mix(from: egui::Color32, to: egui::Color32, amount: f32) -> egui::Color32 {
    from.lerp_to_gamma(to, amount)
}

fn reduced_id() -> egui::Id {
    egui::Id::unique("rustispot-reduced-motion")
}

/// Whether less motion is asked for, as last applied to `ctx`.
pub fn reduced(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp(reduced_id()))
        .unwrap_or(false)
}

/// How long an animation of `seconds` takes: none when less motion is asked
/// for, so it shows where it ends at once.
pub fn seconds(ctx: &egui::Context, seconds: f32) -> f32 {
    if reduced(ctx) { 0.0 } else { seconds }
}

/// A scroll to a place over `seconds`, or at once when less motion is asked
/// for.
pub fn scroll(ctx: &egui::Context, seconds: f32) -> egui::style::ScrollAnimation {
    if reduced(ctx) {
        egui::style::ScrollAnimation::none()
    } else {
        egui::style::ScrollAnimation::duration(seconds)
    }
}

#[cfg(windows)]
fn system_reduced(_desktop_animations: Option<bool>) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled: windows_sys::core::BOOL = 1;
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut windows_sys::core::BOOL).cast(),
            0,
        )
    };
    read != 0 && enabled == 0
}

#[cfg(target_os = "macos")]
fn system_reduced(_desktop_animations: Option<bool>) -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system_reduced(desktop_animations: Option<bool>) -> bool {
    desktop_animations == Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_is_asked_at_most_once_a_second() {
        let mut motion = Motion::default();
        let start = Instant::now();
        motion.refresh(start, None);
        motion.set(true);
        assert!(!motion.refresh(start + Duration::from_millis(500), None));
        assert!(motion.reduced(), "a fresh answer is kept");
    }

    #[test]
    fn a_change_is_reported_once() {
        let mut motion = Motion::default();
        assert!(motion.set(true));
        assert!(!motion.set(true));
        assert!(motion.set(false));
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn linux_follows_the_desktops_animations_setting() {
        assert!(system_reduced(Some(false)));
        assert!(!system_reduced(Some(true)));
        assert!(!system_reduced(None));
    }

    /// The portal wakes the app once when its switch changes; that answer
    /// applies then, even within a second of the last check.
    #[cfg(not(any(windows, target_os = "macos")))]
    #[test]
    fn a_portal_change_applies_within_the_second() {
        let mut motion = Motion::default();
        let start = Instant::now();
        assert!(!motion.refresh(start, Some(true)));
        assert!(motion.refresh(start + Duration::from_millis(100), Some(false)));
        assert!(motion.reduced());
        assert!(
            !motion.refresh(start + Duration::from_millis(200), Some(false)),
            "an unchanged answer waits out the second"
        );
        assert!(motion.refresh(start + Duration::from_millis(300), Some(true)));
        assert!(!motion.reduced());
    }

    #[test]
    fn reduced_motion_turns_egui_easing_off() {
        let ctx = egui::Context::default();
        apply(&ctx, true);
        assert_eq!(ctx.global_style().animation_time, 0.0);
        assert_eq!(
            ctx.global_style().scroll_animation,
            egui::style::ScrollAnimation::none()
        );
        apply(&ctx, false);
        assert_eq!(ctx.global_style().animation_time, ANIMATION_TIME);
        assert_eq!(
            ctx.global_style().scroll_animation,
            egui::style::ScrollAnimation::default()
        );
    }

    /// Only macOS bounces under a trackpad, so only there is there a bounce to
    /// turn off. A palette applied afterwards, to the window or to one view,
    /// does not bring it back.
    #[test]
    fn reduced_motion_turns_the_bounce_off_for_good() {
        fn bounces(style: &egui::Style) -> bool {
            style.spacing.scroll.kinetic.rubber_band
        }
        let ctx = egui::Context::default();
        let palette = crate::theme::Palette::dark();
        for (reduced, expected) in [(true, !cfg!(target_os = "macos")), (false, true)] {
            apply(&ctx, reduced);
            crate::theme::apply(&ctx, &palette);
            assert_eq!(bounces(&ctx.global_style()), expected);
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                crate::theme::apply_local(ui, &palette);
                assert_eq!(bounces(ui.style()), expected);
            });
            output.textures_delta.clear();
        }
    }

    /// The views' own animations read the same preference: none with less
    /// motion, their own length otherwise.
    #[test]
    fn the_views_own_animations_follow_the_preference() {
        let ctx = egui::Context::default();
        assert_eq!(seconds(&ctx, 0.3), 0.3, "motion until told otherwise");
        apply(&ctx, true);
        assert_eq!(seconds(&ctx, 0.3), 0.0);
        assert_eq!(scroll(&ctx, 0.45), egui::style::ScrollAnimation::none());
        apply(&ctx, false);
        assert_eq!(seconds(&ctx, 0.3), 0.3);
        assert_eq!(
            scroll(&ctx, 0.45),
            egui::style::ScrollAnimation::duration(0.45)
        );
    }

    /// Where a spring is at each of `times` after it turns on, drawn at `hz`,
    /// and after turning off again at `back`.
    fn positions(feel: Feel, hz: u32, back: f32, times: &[f32]) -> Vec<f32> {
        let mut spring = Spring::resting(0.0, 0.0);
        spring.follow(1.0, feel, 0.0);
        let mut found = Vec::new();
        for frame in 1..=hz {
            let now = f64::from(frame) / f64::from(hz);
            // The frame at `back` is where the pointer leaves.
            let on = now < f64::from(back) - 1e-6;
            spring.follow(f32::from(on), feel, now);
            if times
                .iter()
                .any(|time| (now - f64::from(*time)).abs() < 1e-6)
            {
                found.push(spring.value);
            }
        }
        found
    }

    const FEELS: [Feel; 3] = [Feel::Snappy, Feel::Smooth, Feel::Gentle];

    #[test]
    fn a_spring_is_in_the_same_place_at_every_frame_rate() {
        // Times every one of the three rates draws a frame at.
        let times = [0.1, 0.2, 0.3, 0.5];
        for feel in FEELS {
            // Turned round on the way, and left alone.
            for back in [0.1, 2.0] {
                let slow = positions(feel, 30, back, &times);
                assert_eq!(slow.len(), times.len());
                for hz in [60, 120] {
                    let fast = positions(feel, hz, back, &times);
                    assert_eq!(fast.len(), times.len());
                    for (slow, fast) in slow.iter().zip(&fast) {
                        assert!(
                            (slow - fast).abs() < 0.002,
                            "{feel:?} at {hz} Hz: {fast}, at 30 Hz: {slow}"
                        );
                    }
                }
            }
        }
    }

    /// Turning round keeps both the place and the speed, and no run of turns
    /// takes a spring past either end.
    #[test]
    fn a_spring_turned_round_half_way_does_not_jump() {
        for feel in FEELS {
            let frame = 1.0 / 120.0;
            let most = feel.rate() * frame;
            let mut spring = Spring::resting(0.0, 0.0);
            let mut on = true;
            let mut now = 0.0;
            spring.follow(1.0, feel, now);
            let mut before = spring.value;
            for step in 1..400 {
                now += f64::from(frame);
                // A burst of turns mid-way, then time to settle, and again.
                if step % 7 == 0 && step % 100 < 50 {
                    on = !on;
                    let speed = spring.velocity;
                    let place = spring.value;
                    spring.follow(f32::from(on), feel, spring.at);
                    if speed != 0.0 {
                        assert_eq!(spring.value, place, "{feel:?} keeps its place");
                        assert_eq!(spring.velocity, speed, "{feel:?} keeps its speed");
                    }
                }
                spring.follow(f32::from(on), feel, now);
                assert!(
                    (spring.value - before).abs() <= most * 3.0,
                    "{feel:?} jumped from {before} to {}",
                    spring.value
                );
                assert!((0.0..=1.0).contains(&spring.value));
                before = spring.value;
            }
        }
    }

    #[test]
    fn a_spring_never_overshoots() {
        for feel in FEELS {
            let mut spring = Spring::resting(0.0, 0.0);
            spring.follow(1.0, feel, 0.0);
            let mut before = spring.value;
            assert!(before > 0.0, "{feel:?} answers in the frame it is asked");
            for step in 1..=120 {
                spring.follow(1.0, feel, f64::from(step) / 120.0);
                assert!(spring.value >= before && spring.value <= 1.0);
                before = spring.value;
            }
            assert!(!spring.moving(), "{feel:?} rests within a second");
        }
    }

    /// The time the window slept belongs to no movement, and a stall during
    /// one only finds it over.
    #[test]
    fn a_long_gap_between_frames_is_safe() {
        for feel in FEELS {
            let mut spring = Spring::resting(0.0, 0.0);
            spring.follow(1.0, feel, 3_600.0);
            assert!(
                spring.value > 0.0 && spring.value < 0.3,
                "{feel:?} starts from rest after an idle hour: {}",
                spring.value
            );
            spring.follow(1.0, feel, 90_000.0);
            assert_eq!((spring.value, spring.velocity), (1.0, 0.0));
            // A clock that steps back holds it where it is.
            spring.follow(0.0, feel, 90_000.0);
            let place = spring.value;
            spring.follow(0.0, feel, 80_000.0);
            assert_eq!(spring.value, place);
        }
    }

    /// Draws one frame at `time` and answers what `add` found, with whether
    /// another frame was asked for at once.
    fn draw(ctx: &egui::Context, time: f64, mut add: impl FnMut(&egui::Ui) -> f32) -> (f32, bool) {
        let mut found = 0.0;
        let mut output = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| found = add(ui),
        );
        output.textures_delta.clear();
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        (found, delay < Duration::from_millis(100))
    }

    #[test]
    fn a_spring_asks_for_frames_only_while_it_moves() {
        for feel in FEELS {
            let ctx = egui::Context::default();
            let id = egui::Id::unique("motion-test");
            let mut time = 0.0;
            // egui asks for a few frames of its own in a new context.
            for _ in 0..5 {
                time += 1.0 / 60.0;
                draw(&ctx, time, |ui| spring(ui.ctx(), id, false, feel));
            }
            let (value, more) = draw(&ctx, time, |ui| spring(ui.ctx(), id, false, feel));
            assert_eq!((value, more), (0.0, false), "{feel:?} at rest is silent");

            let (value, more) = draw(&ctx, time, |ui| spring(ui.ctx(), id, true, feel));
            assert!(value > 0.0 && value < 1.0 && more, "{feel:?} sets off");
            let mut frames = 0;
            loop {
                time += 1.0 / 60.0;
                let (value, more) = draw(&ctx, time, |ui| spring(ui.ctx(), id, true, feel));
                if value == 1.0 {
                    // egui may owe one more frame for the last request.
                    time += 1.0 / 60.0;
                    let (_, more) = draw(&ctx, time, |ui| spring(ui.ctx(), id, true, feel));
                    assert!(!more, "{feel:?} settled and still asks for frames");
                    break;
                }
                assert!(more, "{feel:?} stopped asking at {value}");
                frames += 1;
                assert!(frames < 60, "{feel:?} never settles");
            }
        }
    }

    #[test]
    fn a_restarted_spring_sets_off_from_nothing() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("motion-test");
        let show = |ui: &egui::Ui| spring(ui.ctx(), id, true, Feel::Gentle);
        assert_eq!(draw(&ctx, 0.0, show).0, 1.0, "first seen, it is there");
        let first = draw(&ctx, 0.1, |ui| {
            restart(ui.ctx(), id, Feel::Gentle);
            show(ui)
        });
        assert_eq!(first, (0.0, true));
        let early = draw(&ctx, 0.15, show).0;
        assert!(early > 0.4 && early < 0.7, "quick at first: {early}");
        assert_eq!(draw(&ctx, 1.0, show).0, 1.0);
    }

    /// Less motion ends a spring at once, one already moving included, and
    /// leaves it at rest there.
    #[test]
    fn reduced_motion_puts_springs_where_they_end() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("motion-test");
        let show = |on: bool| {
            move |ui: &egui::Ui| {
                let faded = fade(ui, id, on);
                let sprung = spring(ui.ctx(), id, on, Feel::Smooth);
                if faded == sprung { sprung } else { f32::NAN }
            }
        };
        assert_eq!(draw(&ctx, 0.0, show(false)).0, 0.0);
        let moving = draw(&ctx, 0.1, |ui| spring(ui.ctx(), id, true, Feel::Smooth)).0;
        assert!(moving > 0.0 && moving < 1.0);
        apply(&ctx, true);
        assert_eq!(draw(&ctx, 0.11, show(true)).0, 1.0);
        assert_eq!(draw(&ctx, 0.12, show(false)).0, 0.0);
        let arrived = draw(&ctx, 0.13, |ui| {
            restart(ui.ctx(), id, Feel::Gentle);
            spring(ui.ctx(), id, true, Feel::Gentle)
        });
        assert_eq!(arrived.0, 1.0, "nothing arrives either");
    }

    /// One panel taking another's place does not slide.
    #[test]
    fn a_snapped_spring_does_not_move() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("motion-test");
        draw(&ctx, 0.0, |ui| spring(ui.ctx(), id, false, Feel::Smooth));
        let snapped = draw(&ctx, 0.1, |ui| {
            snap(ui.ctx(), id, true);
            spring(ui.ctx(), id, true, Feel::Smooth)
        });
        assert_eq!(snapped.0, 1.0);
    }
}
