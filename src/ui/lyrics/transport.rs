//! Motion for the transport buttons: a held button shrinks, and letting go
//! plays a short bounce back to size (Spicy Lyrics' `pressAnimation`), and a
//! skip nudges its arrows the way they point and brings them home, so a
//! click reads as having been taken before the song changes. Taps during a
//! nudge queue at most one more. Reduced motion turns both off. The nudge
//! comes from BitChord's `PlayerSkipMotion.kt`.

use std::time::Duration;

use egui::emath::TSTransform;
use egui::{Id, Response, Ui, vec2};

use super::motion::Bezier;

/// How small a held button gets: Spicy's `--ShrinkScale`.
const PRESSED: f32 = 0.9;
/// How long the shrink takes, and its curve.
const SHRINK_S: f32 = 0.175;
const SHRINK_EASE: Bezier = Bezier(0.37, 0.0, 0.63, 1.0);
/// How long the bounce after a press takes.
const BOUNCE_S: f32 = 0.6;
/// CSS's default `ease`, which each step of the bounce uses.
const CSS_EASE: Bezier = Bezier(0.25, 0.1, 0.25, 1.0);
/// The bounce's keyframes: seconds since release, and how far from full
/// size as a share of the shrink (`1 - (1 - PRESSED) * k`).
const BOUNCE: [(f32, f32); 7] = [
    (0.0, 1.0),
    (0.096, -0.32),
    (0.168, 0.13),
    (0.264, -0.05),
    (0.354, 0.02),
    (0.438, -0.01),
    (0.528, 0.0),
];
/// How long one skip nudge takes, out and home.
const NUDGE_S: f64 = 0.6;
/// How far, in points, a nudge carries the arrows.
const NUDGE: f32 = 3.0;

/// One button's motion between frames.
#[derive(Clone, Copy, Default)]
struct State {
    /// When the current hold began, and the size it began from.
    held_since: Option<(f64, f32)>,
    /// When the last press ended, while its bounce runs.
    released_at: Option<f64>,
    /// The size drawn last frame.
    scale: f32,
    nudge_since: Option<f64>,
    queued: bool,
}

/// The size `held` seconds into a hold that began at `from`.
pub(crate) fn shrink(held: f32, from: f32) -> f32 {
    let t = SHRINK_EASE.ease(held / SHRINK_S);
    from + (PRESSED - from) * t
}

/// The size `since` seconds after a press ended: from the pressed size up
/// past full size and settling, then full size.
pub(crate) fn bounce(since: f32) -> f32 {
    let size = |k: f32| 1.0 - (1.0 - PRESSED) * k;
    if since <= 0.0 {
        return size(BOUNCE[0].1);
    }
    for pair in BOUNCE.windows(2) {
        let ((t0, k0), (t1, k1)) = (pair[0], pair[1]);
        if since < t1 {
            let t = CSS_EASE.ease((since - t0) / (t1 - t0));
            return size(k0 + (k1 - k0) * t);
        }
    }
    1.0
}

/// How far along its run a nudge is at `t`, 0 to 1 of [`NUDGE_S`]: out
/// quickly, home slowly, at rest at both ends.
pub(crate) fn nudge(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(2);
    (std::f32::consts::PI * eased).sin().max(0.0)
}

/// Draws a transport button with `draw` and moves what it drew: dipped
/// while held, and for a skip (`direction` −1 back, +1 forward) nudged after
/// a click. Returns `draw`'s response.
pub(crate) fn animated(
    ui: &mut Ui,
    key: Id,
    reduced: bool,
    direction: Option<f32>,
    draw: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let layer = ui.layer_id();
    let start = ui.ctx().graphics(|graphics| {
        graphics
            .get(layer)
            .map_or(egui::layers::ShapeIdx(0), egui::layers::PaintList::next_idx)
    });
    let response = draw(ui);
    if reduced {
        return response;
    }
    let now = ui.input(|input| input.time);
    let mut state: State = ui.data(|data| data.get_temp(key)).unwrap_or(State {
        scale: 1.0,
        ..State::default()
    });
    let held = response.is_pointer_button_down_on();
    if held {
        let (since, from) = *state.held_since.get_or_insert((now, state.scale));
        state.released_at = None;
        state.scale = shrink((now - since) as f32, from);
    } else {
        // A hold that ended, or a click with no hold (one frame, a key,
        // assistive technology), bounces from the pressed size.
        if state.held_since.take().is_some() || response.clicked() {
            state.released_at = Some(now);
        }
        state.scale = match state.released_at {
            Some(at) if now - at < f64::from(BOUNCE_S) => bounce((now - at) as f32),
            _ => {
                state.released_at = None;
                1.0
            }
        };
    }
    let scale = state.scale;

    if direction.is_some() && response.clicked() {
        if state.nudge_since.is_some() {
            state.queued = true;
        } else {
            state.nudge_since = Some(now);
        }
    }
    let mut shift = 0.0;
    if let Some(since) = state.nudge_since {
        let t = ((now - since) / NUDGE_S) as f32;
        if t >= 1.0 {
            state.nudge_since = state.queued.then_some(now);
            state.queued = false;
        } else {
            shift = direction.unwrap_or(0.0) * NUDGE * nudge(t);
        }
    }
    let moving = held || state.released_at.is_some() || state.nudge_since.is_some();
    ui.data_mut(|data| data.insert_temp(key, state));
    if !moving {
        return response;
    }
    // A frame at the display's pace while it moves; nothing once settled.
    ui.ctx()
        .request_repaint_after(Duration::from_secs_f32(1.0 / 60.0));
    let centre = response.rect.center();
    let transform = TSTransform::from_translation(centre.to_vec2() + vec2(shift, 0.0))
        * TSTransform::from_scaling(scale)
        * TSTransform::from_translation(-centre.to_vec2());
    ui.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let end = list.next_idx();
        list.transform_range(start, end, transform);
    });
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nudge_goes_out_and_comes_home() {
        assert_eq!(nudge(0.0), 0.0);
        assert!(nudge(1.0).abs() < 1e-6);
        let peak = (0..=100)
            .map(|i| i as f32 / 100.0)
            .max_by(|a, b| nudge(*a).total_cmp(&nudge(*b)))
            .unwrap();
        assert!(peak < 0.5, "out quicker than home: peak at {peak}");
        assert!((0..=100).all(|i| (0.0..=1.0).contains(&nudge(i as f32 / 100.0))));
    }

    /// Spicy's press: 0.9 after 175 ms of holding, eased at both ends.
    #[test]
    fn a_held_press_shrinks_to_point_nine_in_175_ms() {
        assert_eq!(shrink(0.0, 1.0), 1.0);
        assert!((shrink(SHRINK_S, 1.0) - 0.9).abs() < 1e-4);
        assert!((shrink(1.0, 1.0) - 0.9).abs() < 1e-4, "it holds there");
        let mid = shrink(SHRINK_S / 2.0, 1.0);
        assert!((mid - 0.95).abs() < 0.005, "eased symmetrically: {mid}");
        // A hold that starts mid-bounce starts from where the button is.
        assert_eq!(shrink(0.0, 1.03), 1.03);
    }

    /// The release bounce hits each of Spicy's keyframes and ends at full
    /// size within 600 ms.
    #[test]
    fn a_release_bounces_through_spicys_keyframes() {
        let expected = [
            (0.0, 0.9),
            (0.096, 1.032),
            (0.168, 0.987),
            (0.264, 1.005),
            (0.354, 0.998),
            (0.438, 1.001),
            (0.528, 1.0),
        ];
        for (at, size) in expected {
            assert!((bounce(at) - size).abs() < 1e-4, "{at}: {}", bounce(at));
        }
        assert_eq!(bounce(BOUNCE_S), 1.0);
        let samples: Vec<f32> = (0..=600).map(|i| bounce(i as f32 / 1000.0)).collect();
        let peak = samples.iter().copied().fold(0.0_f32, f32::max);
        assert!((peak - 1.032).abs() < 1e-3, "overshoots once to {peak}");
        assert!(samples.iter().all(|size| (0.8999..=1.0321).contains(size)));
    }
}
