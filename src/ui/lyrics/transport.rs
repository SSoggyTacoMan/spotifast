//! Motion for the transport buttons, after Spicy Lyrics: a held button
//! shrinks, and letting go plays a short bounce back to size (desktop's
//! `pressAnimation`); play and pause morph into each other, each half of
//! the triangle becoming a bar, and a skip moves its triangles on
//! (Mobile's `PlayPauseGlyph` and `SkipGlyph`, drawn by [`super::glyph`]).
//! Taps during a skip queue at most one more. Reduced motion turns all of
//! it off, and the buttons show their plain glyphs.

use std::time::Duration;

use egui::emath::TSTransform;
use egui::layers::ShapeIdx;
use egui::{Color32, Id, LayerId, Rect, Response, Shape, Ui};

use super::glyph;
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
/// Compose's `FastOutSlowInEasing`, which the morph and the skip use.
const FAST_OUT_SLOW_IN: Bezier = Bezier(0.4, 0.0, 0.2, 1.0);
/// How long play takes to become pause, or back.
const MORPH_S: f32 = 0.26;
/// How long one skip's triangles take to move on.
const SKIP_S: f64 = 0.42;
/// How far the other playback controls fade while one is hovered, and how
/// fast: Spicy's `.PlaybackControl` sibling dim.
const SIBLING_DIM: f32 = 0.5;
const SIBLING_DIM_S: f32 = 0.175;

/// Draws a glyph between rest states into the icon's box, with its tint.
type Redraw = Box<dyn FnOnce(Rect, Color32) -> Vec<Shape>>;

/// What a transport button's glyph does besides the press.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Glyph {
    /// Nothing more.
    Plain,
    /// Moves its triangles on when clicked; `forward` for Next.
    Skip { forward: bool },
    /// Morphs between play and pause; `playing` shows pause.
    PlayPause { playing: bool },
}

/// One button's motion between frames.
#[derive(Clone, Copy, Default)]
struct State {
    /// When the current hold began, and the size it began from.
    held_since: Option<(f64, f32)>,
    /// When the last press ended, while its bounce runs.
    released_at: Option<f64>,
    /// The size drawn last frame.
    scale: f32,
    skip_since: Option<f64>,
    queued: bool,
    /// How far from play to pause, unwarped, and when it last moved.
    morph: Option<(f32, f64)>,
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

/// The morph's unwarped progress `elapsed` seconds on from `from` toward
/// `target` (0 play, 1 pause). Turning back part way starts from where it
/// is, rather than from the other end.
pub(crate) fn morph_toward(from: f32, target: f32, elapsed: f32) -> f32 {
    let step = elapsed.max(0.0) / MORPH_S;
    if target > from {
        (from + step).min(target)
    } else {
        (from - step).max(target)
    }
}

/// Draws a transport button with `draw` and moves what it drew: shrunk
/// while held and bouncing back after, and its glyph as `glyph` says.
/// Returns `draw`'s response.
pub(crate) fn animated(
    ui: &mut Ui,
    key: Id,
    reduced: bool,
    glyph: Glyph,
    draw: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let layer = ui.layer_id();
    let start = ui.ctx().graphics(|graphics| {
        graphics
            .get(layer)
            .map_or(ShapeIdx(0), egui::layers::PaintList::next_idx)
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

    // Between rest states the glyph is drawn here, in place of the icon.
    let mut redraw: Option<Redraw> = None;
    match glyph {
        Glyph::Plain => {}
        Glyph::Skip { forward } => {
            if response.clicked() {
                if state.skip_since.is_some() {
                    state.queued = true;
                } else {
                    state.skip_since = Some(now);
                }
            }
            if let Some(since) = state.skip_since {
                let t = (now - since) / SKIP_S;
                if t >= 1.0 {
                    state.skip_since = state.queued.then_some(now);
                    state.queued = false;
                } else {
                    let progress = FAST_OUT_SLOW_IN.ease(t as f32);
                    redraw = Some(Box::new(move |square, tint| {
                        glyph::skip_shapes(square, progress, forward, tint)
                    }));
                }
            }
        }
        Glyph::PlayPause { playing } => {
            let target = if playing { 1.0 } else { 0.0 };
            // First seen: at rest on what it shows.
            let (from, at) = state.morph.unwrap_or((target, now));
            let progress = morph_toward(from, target, (now - at) as f32);
            state.morph = Some((progress, now));
            if progress != target {
                let pause = FAST_OUT_SLOW_IN.ease(progress);
                redraw = Some(Box::new(move |icon, tint| {
                    // The icon drawn is the target's; the morph's box is
                    // the grid square before the play glyph's optical shift.
                    let size = icon.width();
                    let shift =
                        crate::theme::play_glyph_offset(crate::theme::Icon::PlayFilled, size);
                    let square = if playing {
                        icon
                    } else {
                        icon.translate(-shift)
                    };
                    glyph::play_pause_shapes(square.translate(shift * (1.0 - pause)), pause, tint)
                }));
            }
        }
    }

    let moving = held || state.released_at.is_some() || redraw.is_some();
    ui.data_mut(|data| data.insert_temp(key, state));
    if let Some(shapes) = redraw {
        redraw_icon(ui.ctx(), layer, start, shapes);
    }
    if !moving {
        return response;
    }
    // A frame at the display's pace while it moves; nothing once settled.
    ui.ctx()
        .request_repaint_after(Duration::from_secs_f32(1.0 / 60.0));
    let centre = response.rect.center();
    let transform = TSTransform::from_translation(centre.to_vec2())
        * TSTransform::from_scaling(scale)
        * TSTransform::from_translation(-centre.to_vec2());
    ui.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let end = list.next_idx();
        list.transform_range(start, end, transform);
    });
    response
}

/// A row of playback controls, as Spicy Lyrics draws them: while one is
/// hovered the others fade to half, so the one under the pointer stands
/// out. Hover is read from the frame before, so the row needs no layout
/// pass of its own.
pub(crate) struct Row {
    id: Id,
    hovered: Option<Id>,
    now_hovered: Option<Id>,
}

impl Row {
    pub(crate) fn begin(ctx: &egui::Context, id: Id) -> Self {
        Self {
            id,
            hovered: ctx.data(|data| data.get_temp::<Id>(id)),
            now_hovered: None,
        }
    }

    /// One control of the row: [`animated`], faded while a sibling is
    /// hovered. Reduced motion snaps the fade.
    pub(crate) fn control(
        &mut self,
        ui: &mut Ui,
        key: Id,
        reduced: bool,
        glyph: Glyph,
        draw: impl FnOnce(&mut Ui) -> Response,
    ) -> Response {
        let target = sibling_opacity(self.hovered, key);
        let shown = if reduced {
            target
        } else {
            ui.ctx()
                .animate_value_with_time(key.with("sibling-dim"), target, SIBLING_DIM_S)
        };
        let opacity = ui.opacity();
        ui.set_opacity(opacity * shown);
        let response = animated(ui, key, reduced, glyph, draw);
        ui.set_opacity(opacity);
        if response.hovered() {
            self.now_hovered = Some(key);
        }
        response
    }

    /// Keeps this frame's hovered control for the next.
    pub(crate) fn end(self, ctx: &egui::Context) {
        ctx.data_mut(|data| match self.now_hovered {
            Some(key) => {
                data.insert_temp(self.id, key);
            }
            None => data.remove::<Id>(self.id),
        });
    }
}

/// A control's opacity while `hovered` is the row's hovered control.
fn sibling_opacity(hovered: Option<Id>, key: Id) -> f32 {
    if hovered.is_some_and(|hovered| hovered != key) {
        SIBLING_DIM
    } else {
        1.0
    }
}

/// Swaps the icon a button painted, its last textured shape since
/// `start`, for `shapes` drawn in the icon's box with its tint. Nothing
/// changes while the icon's picture is still loading.
fn redraw_icon(ctx: &egui::Context, layer: LayerId, start: ShapeIdx, shapes: Redraw) {
    ctx.graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let found = list
            .all_entries()
            .enumerate()
            .skip(start.0)
            .filter_map(|(index, clipped)| match &clipped.shape {
                Shape::Rect(rect)
                    if rect.brush.as_ref().is_some_and(|brush| {
                        brush.fill_texture_id != egui::TextureId::default()
                    }) =>
                {
                    Some((index, clipped.clip_rect, rect.rect, rect.fill))
                }
                Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => mesh
                    .vertices
                    .first()
                    .map(|vertex| (index, clipped.clip_rect, mesh.calc_bounds(), vertex.color)),
                _ => None,
            })
            .last();
        let Some((index, clip, icon, tint)) = found else {
            return;
        };
        if icon.width() <= 0.0 {
            return;
        }
        list.reset_shape(ShapeIdx(index));
        list.extend(clip, shapes(icon, tint));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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

    /// The morph runs 260 ms either way, and turning back part way starts
    /// from where it is.
    #[test]
    fn the_morph_takes_260_ms_and_turns_back_from_where_it_is() {
        assert_eq!(morph_toward(0.0, 1.0, 0.0), 0.0);
        assert!((morph_toward(0.0, 1.0, 0.13) - 0.5).abs() < 1e-5);
        assert_eq!(morph_toward(0.0, 1.0, MORPH_S), 1.0);
        assert_eq!(
            morph_toward(0.0, 1.0, 5.0),
            1.0,
            "a long gap lands on the end"
        );
        assert!((morph_toward(0.5, 0.0, 0.065) - 0.25).abs() < 1e-5);
        assert_eq!(morph_toward(1.0, 1.0, 0.1), 1.0, "at rest it stays");
        assert_eq!(morph_toward(0.3, 1.0, -1.0), 0.3, "time never runs back");
        // The eased curve ends where it starts and stops.
        assert_eq!(FAST_OUT_SLOW_IN.ease(0.0), 0.0);
        assert_eq!(FAST_OUT_SLOW_IN.ease(1.0), 1.0);
    }

    /// Only the others fade while one control is hovered; with none
    /// hovered, all show in full.
    #[test]
    fn hovering_one_control_dims_its_siblings_to_half() {
        let (play, next) = (Id::unique("play"), Id::unique("next"));
        assert_eq!(sibling_opacity(None, play), 1.0);
        assert_eq!(sibling_opacity(Some(play), play), 1.0);
        assert_eq!(sibling_opacity(Some(play), next), 0.5);
    }
}
