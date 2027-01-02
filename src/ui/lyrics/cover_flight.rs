//! The playing song's cover growing from where it is, in the player bar or
//! the Now Playing panel, into its place in full screen, and shrinking back
//! on leaving.
//!
//! Only the picture flies. Each place keeps its cover, and everything that
//! takes clicks, where it rests: the shapes painted there this frame are
//! blanked and the cover is painted on its way instead. One spring says how
//! far along it is, so turning round half way carries on from there.

use egui::emath::TSTransform;
use egui::layers::{PaintList, ShapeIdx};
use egui::{Context, CornerRadius, Id, LayerId, Rect, Shape, Vec2};

use crate::motion::{self, Feel};

/// A place that shows the playing song's cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Bar,
    Panel,
    FullScreen,
}

/// Where a place last showed the cover, and the shapes it painted there.
#[derive(Clone, Copy, Debug)]
struct Spot {
    rect: Rect,
    radius: f32,
    layer: LayerId,
    shapes: (usize, usize),
    frame: u64,
    /// The window's corner on the screen then, where the system tells.
    window: Vec2,
}

#[derive(Clone, Copy, Debug, Default)]
struct Flight {
    bar: Option<Spot>,
    panel: Option<Spot>,
    full: Option<Spot>,
    /// Which place outside full screen it flies from or to, for the whole
    /// of one flight, so turned round it goes back the way it came.
    from: Option<Place>,
    /// Whether full screen is open, once a frame has said.
    open: Option<bool>,
    /// How far into full screen the cover is, 0 to 1.
    along: f32,
}

impl Flight {
    fn spot(&self, place: Place) -> Option<Spot> {
        match place {
            Place::Bar => self.bar,
            Place::Panel => self.panel,
            Place::FullScreen => self.full,
        }
    }

    fn flying(&self) -> bool {
        self.along > 0.0 && self.along < 1.0
    }

    /// The larger cover of the two places outside full screen that showed
    /// one in `frame`.
    fn outside(&self, frame: u64) -> Option<Place> {
        [Place::Panel, Place::Bar]
            .into_iter()
            .find(|place| self.spot(*place).is_some_and(|spot| spot.frame == frame))
    }
}

fn state_id() -> Id {
    Id::unique("cover-flight")
}

fn spring_id() -> Id {
    Id::unique("cover-flight-along")
}

fn load(ctx: &Context) -> Flight {
    ctx.data(|data| data.get_temp(state_id()))
        .unwrap_or_default()
}

fn store(ctx: &Context, flight: Flight) {
    ctx.data_mut(|data| data.insert_temp(state_id(), flight));
}

fn window_corner(ctx: &Context) -> Vec2 {
    ctx.input(|input| input.viewport().inner_rect)
        .map_or(Vec2::ZERO, |rect| rect.min.to_vec2())
}

/// The next shape's place in `layer`'s list.
pub(crate) fn next_shape(ctx: &Context, layer: LayerId) -> usize {
    ctx.graphics(|graphics| graphics.get(layer).map_or(0, |list| list.next_idx().0))
}

/// Notes that `place` has just painted the cover at `rect`, as the shapes
/// from `start` on. One partly scrolled away is not noted: a flight from it
/// would show what the list hides.
pub(crate) fn painted(ui: &egui::Ui, place: Place, rect: Rect, radius: f32, start: usize) {
    if !ui.clip_rect().expand(1.0).contains_rect(rect) {
        return;
    }
    let ctx = ui.ctx();
    let layer = ui.layer_id();
    let spot = Some(Spot {
        rect,
        radius,
        layer,
        shapes: (start, next_shape(ctx, layer)),
        frame: ctx.cumulative_frame_nr(),
        window: window_corner(ctx),
    });
    let mut flight = load(ctx);
    match place {
        Place::Bar => flight.bar = spot,
        Place::Panel => flight.panel = spot,
        Place::FullScreen => flight.full = spot,
    }
    store(ctx, flight);
}

/// Moves the flight on for this frame, before anything is drawn. It sets off
/// only from a cover the frame before showed; otherwise full screen simply
/// opens or closes.
pub(crate) fn begin(ctx: &Context, open: bool) {
    let mut flight = load(ctx);
    let last = ctx.cumulative_frame_nr().wrapping_sub(1);
    if flight.open != Some(open) && !flight.flying() {
        flight.from = None;
        let sets_off = flight.open.is_some()
            && if open {
                flight.from = flight.outside(last);
                flight.from.is_some()
            } else {
                flight.full.is_some_and(|spot| spot.frame == last)
            };
        if !sets_off {
            motion::snap(ctx, spring_id(), open);
        }
    }
    flight.open = Some(open);
    flight.along = motion::spring(ctx, spring_id(), open, Feel::Smooth);
    store(ctx, flight);
}

/// How much of what lies over the full screen cover shows: nothing until the
/// cover is nearly in place, then all of it as it lands.
pub(crate) fn landed(ctx: &Context) -> f32 {
    let flight = load(ctx);
    if flight.flying() {
        ((flight.along - 0.85) / 0.15).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// How far into full screen the cover is, for a test of the whole window.
#[cfg(test)]
pub(crate) fn along(ctx: &Context) -> f32 {
    load(ctx).along
}

/// Paints the cover on its way, over the page, once both places have drawn.
/// Leaving full screen its place there is no longer drawn, so `full` paints
/// the cover again: at the rect it is given, always the size it had there,
/// so no copy of the picture is made for a size it only passes through.
pub(crate) fn end(ui: &mut egui::Ui, full: impl FnOnce(&egui::Ui, Rect, f32)) {
    let ctx = ui.ctx().clone();
    let ctx = &ctx;
    let mut flight = load(ctx);
    if !flight.flying() {
        return;
    }
    let frame = ctx.cumulative_frame_nr();
    let open = flight.open == Some(true);
    flight.from = flight.from.or_else(|| flight.outside(frame));
    let outside = flight.from.and_then(|place| flight.spot(place));
    let in_full = flight.full.filter(|spot| !open || spot.frame == frame);
    let (Some(outside), Some(in_full)) = (outside, in_full) else {
        // No cover at one end: a Canvas fills its place, or only the words
        // show. Nothing to fly.
        motion::snap(ctx, spring_id(), open);
        flight.along = f32::from(open);
        store(ctx, flight);
        return;
    };
    store(ctx, flight);

    let window = window_corner(ctx);
    let here = |spot: Spot| spot.rect.translate(spot.window - window);
    let (small, large) = (here(outside), here(in_full));
    let along = flight.along;
    let at = Rect::from_min_max(
        small.min.lerp(large.min, along),
        small.max.lerp(large.max, along),
    );
    let radius = egui::lerp(outside.radius..=in_full.radius, along);

    let (layer, start, drawn) = if open {
        (in_full.layer, in_full.shapes, in_full.rect)
    } else {
        // Painted where nothing is clipped; the flight clips it to the
        // window below.
        let clip = ui.clip_rect();
        ui.set_clip_rect(Rect::EVERYTHING);
        let layer = ui.layer_id();
        let start = next_shape(ctx, layer);
        full(ui, large, in_full.radius);
        ui.set_clip_rect(clip);
        (layer, (start, next_shape(ctx, layer)), large)
    };
    if drawn.width() < 1.0 {
        return;
    }
    let scale = at.width() / drawn.width();
    let transform = TSTransform::from_translation(at.min.to_vec2())
        * TSTransform::from_scaling(scale)
        * TSTransform::from_translation(-drawn.min.to_vec2());
    let clip = ctx.content_rect();
    ctx.graphics_mut(|graphics| {
        let taken = take(graphics.entry(layer), start);
        if !open && outside.frame == frame {
            take(graphics.entry(outside.layer), outside.shapes);
        }
        let list = graphics.entry(layer);
        for mut clipped in taken {
            clipped.transform(transform);
            in_flight(&mut clipped.shape, radius, along);
            list.add(clipped.clip_rect.intersect(clip), clipped.shape);
        }
    });
}

/// Takes the shapes `from..to` out of `list`, leaving nothing in their place.
fn take(list: &mut PaintList, (from, to): (usize, usize)) -> Vec<egui::epaint::ClippedShape> {
    let taken: Vec<_> = list
        .all_entries()
        .skip(from)
        .take(to.saturating_sub(from))
        .cloned()
        .collect();
    for index in from..from + taken.len() {
        list.reset_shape(ShapeIdx(index));
    }
    taken
}

/// Gives a cover's shape its look part way: corners between the two places',
/// the full screen's shadow coming in, and no snapping to whole pixels, which
/// would make a slow end stutter.
fn in_flight(shape: &mut Shape, radius: f32, along: f32) {
    match shape {
        Shape::Vec(shapes) => {
            for shape in shapes {
                in_flight(shape, radius, along);
            }
        }
        Shape::Rect(rect) => {
            rect.round_to_pixels = Some(false);
            if rect.blur_width > 0.0 {
                rect.fill = rect.fill.gamma_multiply(along);
            }
            if rect.corner_radius != CornerRadius::ZERO {
                rect.corner_radius = CornerRadius::same(radius.round().clamp(0.0, 127.0) as u8);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, pos2, vec2};

    const SMALL: Rect = Rect {
        min: pos2(10.0, 700.0),
        max: pos2(66.0, 756.0),
    };
    const LARGE: Rect = Rect {
        min: pos2(100.0, 100.0),
        max: pos2(600.0, 600.0),
    };

    struct Stand {
        ctx: Context,
        time: f64,
        /// What the pointer does in the next frame.
        events: Vec<egui::Event>,
        /// Whether the full screen cover was clicked in the last one.
        clicked: bool,
    }

    impl Stand {
        fn new(reduced: bool) -> Self {
            let ctx = Context::default();
            motion::apply(&ctx, reduced);
            Self {
                ctx,
                time: 0.0,
                events: Vec::new(),
                clicked: false,
            }
        }

        /// One frame with full screen `open`: the white squares drawn, and
        /// whether another frame is wanted at once. Full screen has a still
        /// cover only if `still`.
        fn frame(&mut self, open: bool, still: bool) -> (Vec<Rect>, bool) {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                time: Some(self.time),
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1000.0, 800.0))),
                events: std::mem::take(&mut self.events),
                ..Default::default()
            };
            let mut clicked = false;
            let paint = |ui: &egui::Ui, rect: Rect, radius: f32| {
                ui.painter().rect_filled(rect, radius, Color32::WHITE);
            };
            let mut output = self.ctx.run_ui(input, |ui| {
                begin(ui.ctx(), open);
                let start = next_shape(ui.ctx(), ui.layer_id());
                if !open {
                    paint(ui, SMALL, 6.0);
                    painted(ui, Place::Bar, SMALL, 6.0, start);
                } else if still {
                    let id = Id::unique("large");
                    clicked = ui.interact(LARGE, id, egui::Sense::click()).clicked();
                    paint(ui, LARGE, 12.0);
                    painted(ui, Place::FullScreen, LARGE, 12.0, start);
                }
                end(ui, paint);
            });
            self.clicked = clicked;
            output.textures_delta.clear();
            let covers = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Rect(rect) if rect.fill == Color32::WHITE => Some(rect.rect),
                    _ => None,
                })
                .collect();
            let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            (covers, delay.is_zero())
        }

        fn rest(&mut self, open: bool) {
            for _ in 0..60 {
                self.frame(open, true);
            }
        }
    }

    /// The one cover a frame drew.
    fn only(covers: &[Rect]) -> Rect {
        assert_eq!(covers.len(), 1, "the cover is never in two places");
        covers[0]
    }

    #[test]
    fn the_cover_grows_into_full_screen_and_rests_there() {
        let mut stand = Stand::new(false);
        stand.rest(false);
        let mut last = SMALL.width();
        for _ in 0..8 {
            let (covers, more) = stand.frame(true, true);
            let width = only(&covers).width();
            assert!(width > last && width < LARGE.width(), "{last} to {width}");
            assert!(more, "a flying cover asks for its next frame");
            last = width;
        }
        stand.rest(true);
        assert_eq!(stand.frame(true, true), (vec![LARGE], false));

        let (covers, _) = stand.frame(false, true);
        let width = only(&covers).width();
        assert!(width < LARGE.width() && width > SMALL.width(), "{width}");
        stand.rest(false);
        assert_eq!(stand.frame(false, true), (vec![SMALL], false));
    }

    /// Leaving half way in, the cover goes on from where it is, and back in
    /// again the same.
    #[test]
    fn turning_round_half_way_never_jumps() {
        let mut stand = Stand::new(false);
        stand.rest(false);
        let mut last = SMALL;
        // The most one frame covers, straight through.
        let mut step: f32 = 0.0;
        for _ in 0..4 {
            let at = only(&stand.frame(true, true).0);
            step = step.max(at.width() - last.width());
            last = at;
        }
        for open in [false, true, false] {
            for _ in 0..3 {
                let at = only(&stand.frame(open, true).0);
                assert!(
                    (at.width() - last.width()).abs() <= step * 1.5
                        && at.min.distance(last.min) <= step * 1.5,
                    "{last:?} to {at:?} in one frame, {step} at most before"
                );
                last = at;
            }
        }
        stand.rest(false);
        assert_eq!(stand.frame(false, true), (vec![SMALL], false));
    }

    /// Full screen takes clicks where things rest from its first frame, far
    /// from where the cover still is.
    #[test]
    fn a_click_lands_while_the_cover_is_on_its_way() {
        let mut stand = Stand::new(false);
        stand.rest(false);
        let at = LARGE.right_top() + vec2(-5.0, 5.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        stand.events = vec![egui::Event::PointerMoved(at)];
        stand.frame(true, true);
        stand.events = vec![button(true)];
        stand.frame(true, true);
        stand.events = vec![button(false)];
        let cover = only(&stand.frame(true, true).0);
        assert!(stand.clicked);
        assert!(!cover.contains(at), "{cover:?} is not there yet");
    }

    #[test]
    fn with_less_motion_the_cover_is_simply_there() {
        let mut stand = Stand::new(true);
        stand.rest(false);
        assert_eq!(stand.frame(true, true), (vec![LARGE], false));
        assert_eq!(stand.frame(false, true), (vec![SMALL], false));
    }

    /// A Canvas in the cover's place, or the words alone, leave nothing to
    /// fly to.
    #[test]
    fn without_a_cover_at_both_ends_nothing_flies() {
        let mut stand = Stand::new(false);
        stand.rest(false);
        assert!(stand.frame(true, false).0.is_empty());
        for _ in 0..3 {
            stand.frame(true, false);
        }
        assert!(!stand.frame(true, false).1, "nothing keeps repainting");
        assert_eq!(only(&stand.frame(false, false).0), SMALL);
    }
}
