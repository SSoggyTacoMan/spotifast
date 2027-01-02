//! Motion for the transport buttons: a held button shrinks, as Spicy Lyrics
//! has it, and comes back to size on the same spring every control uses
//! ([`crate::motion`]); play and pause morph into each other, each half of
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
use crate::motion::{self, Feel};
use crate::theme::Icon;

/// How small a held button gets: Spicy's `--ShrinkScale`.
const PRESSED: f32 = 0.9;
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
    skip_since: Option<f64>,
    queued: bool,
    /// How far from play to pause, unwarped, and when it last moved.
    morph: Option<(f32, f64)>,
}

/// A button's size, `pressed` of the way down.
fn press_scale(pressed: f32) -> f32 {
    1.0 - (1.0 - PRESSED) * pressed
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
/// while held, and its glyph as `glyph` says.
/// Returns `draw`'s response.
pub(crate) fn animated(
    ui: &mut Ui,
    key: Id,
    reduced: bool,
    glyph: Glyph,
    draw: impl FnOnce(&mut Ui) -> Response,
) -> Response {
    let layer = ui.layer_id();
    let start = next_shape(ui.ctx(), layer);
    let response = draw(ui);
    if reduced {
        return response;
    }
    let now = ui.input(|input| input.time);
    let mut state: State = ui.data(|data| data.get_temp(key)).unwrap_or_default();
    // A click with no hold, from a key or assistive technology, dips too.
    let down = response.is_pointer_button_down_on() || response.clicked();
    let pressed = motion::spring(ui.ctx(), key.with("press"), down, Feel::Snappy);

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
            // At rest it asked for no frames, so the time since the last one
            // is not the morph's.
            let resting = from == 0.0 || from == 1.0;
            let longest = if resting { 1.0 / 60.0 } else { MORPH_S };
            let progress = morph_toward(from, target, ((now - at) as f32).min(longest));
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

    let morphing = redraw.is_some() || state.skip_since.is_some();
    ui.data_mut(|data| data.insert_temp(key, state));
    if let Some(shapes) = redraw {
        redraw_icon(ui.ctx(), layer, start, shapes);
    }
    if morphing {
        // A frame at the display's pace while it moves; the press asks for
        // its own.
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f32(1.0 / 60.0));
    }
    if pressed <= 0.0 {
        return response;
    }
    let centre = response.rect.center();
    scale_shapes(ui.ctx(), layer, start, centre, press_scale(pressed));
    response
}

/// How small a heart's filled state starts out.
const GROWS_FROM: f32 = 0.7;

/// A button whose press turns its icon into another: the old one fades out
/// under the new one fading in, instead of a cut. The button draws
/// [`Turn::icon`] in the colours [`Turn::leaving`] gives, and
/// [`Turn::paint`] adds the rest. At rest that is the plain button.
pub(crate) struct Turn {
    shown: f32,
    from: (Icon, f32),
    to: (Icon, f32),
    /// The size `to` starts out at, of its own.
    grows_from: f32,
}

impl Turn {
    /// `key`'s button, which shows `to` while `on` and `from` otherwise,
    /// each an icon and its size. Seen for the first time it is at rest.
    pub(crate) fn new(ui: &Ui, key: Id, on: bool, from: (Icon, f32), to: (Icon, f32)) -> Self {
        Self {
            shown: motion::fade(ui, key.with("turn"), on),
            from,
            to,
            grows_from: 1.0,
        }
    }

    /// A heart `size` points wide that fills as its song is `saved`.
    pub(crate) fn heart(ui: &Ui, key: Id, saved: bool, size: f32) -> Self {
        Self::saving(ui, key, saved, (Icon::Heart, Icon::HeartFilled), size)
    }

    /// A button `size` points wide that saves: of its two icons the one for
    /// `saved` grows into place as it shows.
    pub(crate) fn saving(
        ui: &Ui,
        key: Id,
        saved: bool,
        (unsaved, kept): (Icon, Icon),
        size: f32,
    ) -> Self {
        Self {
            grows_from: GROWS_FROM,
            ..Self::new(ui, key, saved, (unsaved, size), (kept, size))
        }
    }

    /// Whether it is between its two icons.
    pub(crate) fn turning(&self) -> bool {
        self.shown > 0.0 && self.shown < 1.0
    }

    fn drawn(&self) -> (Icon, f32) {
        if self.shown >= 1.0 {
            self.to
        } else {
            self.from
        }
    }

    /// The icon the button itself draws.
    pub(crate) fn icon(&self) -> Icon {
        self.drawn().0
    }

    /// The size of [`Turn::icon`].
    pub(crate) fn size(&self) -> f32 {
        self.drawn().1
    }

    /// `color` for the icon the button itself draws, as it gives way.
    pub(crate) fn leaving(&self, color: Color32) -> Color32 {
        if self.turning() {
            color.gamma_multiply(1.0 - self.shown)
        } else {
            color
        }
    }

    /// Paints what has come of the new icon over the `button` just drawn, in
    /// its colours at rest and under the pointer.
    pub(crate) fn paint(&self, ui: &Ui, button: &Response, [rest, hover]: [Color32; 2]) {
        if !self.turning() {
            return;
        }
        let color = if button.hovered() { hover } else { rest };
        let (icon, size) = self.to;
        let centre = button.rect.center();
        let layer = ui.layer_id();
        let start = next_shape(ui.ctx(), layer);
        // Drawn at its full size and then scaled, so the icon is not made
        // again for every size on the way.
        let rect = Rect::from_center_size(centre, egui::Vec2::splat(size));
        crate::theme::paint_icon(ui, icon, rect, size, color.gamma_multiply(self.shown));
        let scale = egui::lerp(self.grows_from..=1.0, self.shown);
        scale_shapes(ui.ctx(), layer, start, centre, scale);
    }
}

/// The next shape's place in `layer`'s list.
fn next_shape(ctx: &egui::Context, layer: LayerId) -> ShapeIdx {
    ctx.graphics(|graphics| {
        graphics
            .get(layer)
            .map_or(ShapeIdx(0), egui::layers::PaintList::next_idx)
    })
}

/// Scales what `layer` holds from `start` on about `centre`.
fn scale_shapes(
    ctx: &egui::Context,
    layer: LayerId,
    start: ShapeIdx,
    centre: egui::Pos2,
    scale: f32,
) {
    let transform = TSTransform::from_translation(centre.to_vec2())
        * TSTransform::from_scaling(scale)
        * TSTransform::from_translation(-centre.to_vec2());
    ctx.graphics_mut(|graphics| {
        let list = graphics.entry(layer);
        let end = list.next_idx();
        list.transform_range(start, end, transform);
    });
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

    /// A pressed heart passes from one icon to the other, each fainter or
    /// stronger with every frame, and then rests as the plain button. Seen
    /// for the first time, or with less motion, it does not turn at all.
    #[test]
    fn a_pressed_heart_eases_into_its_new_state() {
        let ctx = egui::Context::default();
        motion::apply(&ctx, false);
        let mut time = 0.0;
        // The heart's icon, how much of it is left, and whether it turns and
        // another frame is wanted at once.
        let mut draw = |saved: bool| {
            time += 1.0 / 60.0;
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut seen = None;
            let mut output = ctx.run_ui(input, |ui| {
                let turn = Turn::heart(ui, Id::unique("heart"), saved, 16.0);
                let left = turn.leaving(Color32::WHITE).a();
                seen = Some((turn.icon(), left, turn.turning()));
            });
            output.textures_delta.clear();
            let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            let (icon, left, turning) = seen.expect("the heart is drawn");
            (icon, left, turning, delay.is_zero())
        };
        // egui asks for frames of its own at first.
        for _ in 0..5 {
            draw(false);
        }
        assert!(draw(false) == (Icon::Heart, 255, false, false));
        let mut last = 255;
        for _ in 0..4 {
            let (icon, left, turning, more) = draw(true);
            assert!(icon == Icon::Heart && turning && more);
            assert!(left < last, "{last} to {left}");
            last = left;
        }
        for _ in 0..40 {
            draw(true);
        }
        assert!(draw(true) == (Icon::HeartFilled, 255, false, false));
        motion::apply(&ctx, true);
        let (icon, left, turning, _) = draw(false);
        assert!(icon == Icon::Heart && left == 255 && !turning);
    }

    /// Holding a button takes it to 0.9 and letting go brings it straight
    /// back, never past full size. Held still or let go, it then rests and
    /// asks for no more frames.
    #[test]
    fn a_held_button_shrinks_and_comes_back_without_a_bounce() {
        const SIDE: f32 = 40.0;
        let ctx = egui::Context::default();
        let at = egui::pos2(50.0, 50.0);
        let mut time = 0.0;
        let mut draw = |events: Vec<egui::Event>| {
            time += 1.0 / 60.0;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(200.0, 200.0),
                )),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                animated(ui, Id::unique("press"), false, Glyph::Plain, |ui| {
                    let rect = Rect::from_center_size(at, egui::Vec2::splat(SIDE));
                    let response =
                        ui.interact(rect, Id::unique("press-button"), egui::Sense::click());
                    ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
                    response
                });
            });
            output.textures_delta.clear();
            let width = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    Shape::Rect(rect) if rect.fill == Color32::WHITE => Some(rect.rect.width()),
                    _ => None,
                })
                .expect("the button is drawn");
            let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            (width / SIDE, delay < Duration::from_millis(100))
        };
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        draw(vec![]);
        assert_eq!(draw(vec![egui::Event::PointerMoved(at)]).0, 1.0);

        let mut last = draw(vec![button(true)]).0;
        assert!(last < 1.0, "it gives in the frame it is pressed: {last}");
        for _ in 0..30 {
            let size = draw(vec![]).0;
            assert!(size <= last && size > PRESSED - 1e-3);
            last = size;
        }
        let (size, more) = draw(vec![]);
        assert!((size - PRESSED).abs() < 1e-3, "{size}");
        assert!(!more, "a button held still draws nothing new");

        last = draw(vec![button(false)]).0;
        for _ in 0..30 {
            let size = draw(vec![]).0;
            assert!(size >= last - 1e-5 && size <= 1.0, "{last} to {size}");
            last = size;
        }
        assert_eq!(draw(vec![]), (1.0, false));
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
