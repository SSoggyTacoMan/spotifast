//! Motion for the transport buttons: a press dips the button and springs it
//! back, and a skip nudges its arrows the way they point and brings them
//! home, so a click reads as having been taken before the song changes.
//! Taps during a nudge queue at most one more. Reduced motion turns both off.
//! The idea comes from BitChord's `PlayerPlayPauseMotion.kt` and
//! `PlayerSkipMotion.kt`.

use egui::emath::TSTransform;
use egui::{Id, Response, Ui, vec2};

use super::motion::Spring;

/// How small a held button gets.
const PRESSED: f32 = 0.88;
/// How long one skip nudge takes, out and home.
const NUDGE_S: f64 = 0.6;
/// How far, in points, a nudge carries the arrows.
const NUDGE: f32 = 3.0;

/// One button's motion between frames.
#[derive(Clone, Copy)]
struct State {
    press: Spring,
    last: f64,
    nudge_since: Option<f64>,
    queued: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            press: Spring::new(1.0, 5.0, 0.55),
            last: 0.0,
            nudge_since: None,
            queued: false,
        }
    }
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
    let mut state: State = ui.data(|data| data.get_temp(key)).unwrap_or_default();
    let dt = if state.last == 0.0 {
        0.0
    } else {
        ((now - state.last) as f32).clamp(0.0, 0.1)
    };
    state.last = now;
    let held = response.is_pointer_button_down_on();
    state.press.set_goal(if held { PRESSED } else { 1.0 });
    let scale = state.press.step(dt);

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
    let moving = held || (scale - 1.0).abs() > 1e-3 || state.nudge_since.is_some();
    ui.data_mut(|data| data.insert_temp(key, state));
    if !moving {
        return response;
    }
    ui.ctx().request_repaint();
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

    #[test]
    fn a_held_press_dips_and_springs_back() {
        let mut spring = State::default().press;
        spring.set_goal(PRESSED);
        let mut value = 1.0;
        for _ in 0..60 {
            value = spring.step(1.0 / 60.0);
        }
        assert!((value - PRESSED).abs() < 0.02, "dipped to {value}");
        spring.set_goal(1.0);
        for _ in 0..90 {
            value = spring.step(1.0 / 60.0);
        }
        assert!((value - 1.0).abs() < 0.01, "back to {value}");
    }
}
