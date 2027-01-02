//! A page's rows arriving: when a page that was waiting shows its first
//! songs, the rows on screen fade in and rise a little, each just after the
//! one above it. It happens once for a page. Scrolling, sorting, a refresh
//! and coming back to a page that has loaded show the rows at rest.
//!
//! Only the picture moves, so a row takes clicks where it rests from its
//! first frame.

use std::collections::HashSet;

use egui::emath::TSTransform;
use egui::layers::ShapeIdx;
use egui::{Context, Id, LayerId, Ui};

use crate::model::Page;
use crate::motion::{self, Feel};

/// How long a row waits for the one above it, in seconds, and how many rows
/// wait at all: the rest come with the last of them, so a tall window is not
/// slower to read.
const STAGGER: f32 = 0.016;
const STAGGERED: usize = 8;
/// How far below its place a row starts, in points.
const RISE: f32 = 6.0;
/// How much of a row shows at first. From nothing, the page would blink
/// where the placeholders were.
const FAINTEST: f32 = 0.35;

#[derive(Clone, Copy, Debug)]
struct Active {
    page: Id,
    since: f64,
    /// The rows on screen in the first frame. Others, scrolled to later,
    /// are at rest.
    rows: Option<(usize, usize)>,
}

#[derive(Clone, Default)]
struct State {
    /// The pages that have shown songs.
    loaded: HashSet<Id>,
    /// The page last drawn, and the frame it was.
    drawn: Option<(Id, u64)>,
    active: Option<Active>,
}

fn state_id() -> Id {
    Id::unique("rows-arrival")
}

fn page_id(page: &Page) -> Id {
    Id::unique(("rows-arrival-page", page))
}

/// Notes that `page` has been drawn in this frame, songs or not. Rows still
/// arriving on the page before it are at rest once that is come back to.
pub(super) fn page_drawn(ctx: &Context, page: &Page) {
    let page = page_id(page);
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<State>(state_id());
        state.drawn = Some((page, frame));
        state.active = state.active.filter(|active| active.page == page);
    });
}

/// The rows of `page`, which has songs to show. They arrive if the frame
/// before showed the page without any; a page opened with its songs at hand
/// arrives as a whole.
pub(super) fn begin(ctx: &Context, page: &Page) -> Rows {
    let page = page_id(page);
    let now = ctx.input(|input| input.time);
    let last = ctx.cumulative_frame_nr().wrapping_sub(1);
    let reduced = motion::reduced(ctx);
    let active = ctx.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<State>(state_id());
        if state.loaded.insert(page) && state.drawn == Some((page, last)) {
            state.active = Some(Active {
                page,
                since: now,
                rows: None,
            });
        }
        if reduced || state.active.is_some_and(|active| active.page != page) {
            state.active = None;
        }
        state.active
    });
    Rows { active, now }
}

/// Rows at rest, for a list whose songs are still to come.
pub(super) fn still() -> Rows {
    Rows {
        active: None,
        now: 0.0,
    }
}

/// How far a row `place` rows down the screen has come, 0 to 1, `elapsed`
/// seconds after the first set off.
fn shown(place: usize, elapsed: f32) -> f32 {
    motion::arrived(
        elapsed - place.min(STAGGERED) as f32 * STAGGER,
        Feel::Smooth,
    )
}

/// One frame of a page's rows, arriving or at rest.
pub(super) struct Rows {
    active: Option<Active>,
    now: f64,
}

/// A row between [`Rows::row`] and [`Row::end`].
pub(super) struct Row {
    layer: LayerId,
    start: ShapeIdx,
    opacity: f32,
    shown: f32,
}

impl Rows {
    /// Starts drawing row `index`, or one cell of it: what `ui` paints until
    /// [`Row::end`] arrives with the row. `None` for a row at rest, which
    /// costs nothing.
    pub(super) fn row(&mut self, ui: &mut Ui, index: usize) -> Option<Row> {
        let active = self.active.as_mut()?;
        let elapsed = (self.now - active.since).max(0.0) as f32;
        if elapsed <= 0.0 {
            let (first, last) = active.rows.unwrap_or((index, index));
            active.rows = Some((first.min(index), last.max(index)));
        }
        let (first, last) = active.rows?;
        if !(first..=last).contains(&index) {
            return None;
        }
        let shown = shown(index - first, elapsed);
        if shown >= 1.0 {
            return None;
        }
        let layer = ui.layer_id();
        let start = ui.ctx().graphics(|graphics| {
            graphics
                .get(layer)
                .map_or(ShapeIdx(0), egui::layers::PaintList::next_idx)
        });
        let opacity = ui.opacity();
        ui.set_opacity(opacity * egui::lerp(FAINTEST..=1.0, shown));
        Some(Row {
            layer,
            start,
            opacity,
            shown,
        })
    }

    /// Once the rows are drawn: asks for the next frame while any is on its
    /// way, and forgets the arrival once the last is in place.
    pub(super) fn end(self, ctx: &Context) {
        let Some(active) = self.active else {
            return;
        };
        let elapsed = (self.now - active.since).max(0.0) as f32;
        let moving = active
            .rows
            .is_some_and(|(first, last)| shown(last - first, elapsed) < 1.0);
        ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<State>(state_id()).active = moving.then_some(active);
        });
        if moving {
            ctx.request_repaint();
        }
    }
}

impl Row {
    /// Lowers what the row painted by what is left of its rise. The clip
    /// stays, so nothing leaves the page's card, and the text keeps its
    /// layout: only the finished picture moves.
    pub(super) fn end(self, ui: &mut Ui) {
        ui.set_opacity(self.opacity);
        let rise = TSTransform::from_translation(egui::vec2(0.0, (1.0 - self.shown) * RISE));
        ui.ctx().graphics_mut(|graphics| {
            let list = graphics.entry(self.layer);
            for index in self.start.0..list.next_idx().0 {
                list.mutate_shape(ShapeIdx(index), |clipped| {
                    clipped.transform_after_tessellation =
                        rise * clipped.transform_after_tessellation;
                });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, Rect, Sense, Shape, pos2, vec2};

    const HEIGHT: f32 = 40.0;

    struct Stand {
        ctx: Context,
        time: f64,
    }

    /// What one frame drew: each row with how far it is below its place and
    /// how much of it shows, the rows clicked, and whether another frame is
    /// wanted at once.
    struct Drawn {
        rows: Vec<(f32, u8)>,
        clicked: Vec<usize>,
        more: bool,
    }

    impl Drawn {
        fn at_rest(&self) -> bool {
            self.rows.iter().all(|row| *row == (0.0, 255)) && !self.more
        }
    }

    impl Stand {
        fn new(reduced: bool) -> Self {
            let ctx = Context::default();
            motion::apply(&ctx, reduced);
            Self { ctx, time: 0.0 }
        }

        /// Draws `page` with the rows `rows`, none while it loads.
        fn frame(
            &mut self,
            page: &Page,
            rows: std::ops::Range<usize>,
            events: Vec<egui::Event>,
        ) -> Drawn {
            self.time += 1.0 / 60.0;
            let input = egui::RawInput {
                time: Some(self.time),
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(400.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut clicked = Vec::new();
            let mut output = self.ctx.run_ui(input, |ui| {
                if !rows.is_empty() {
                    let mut arriving = begin(ui.ctx(), page);
                    for (place, index) in rows.clone().enumerate() {
                        let rect = Rect::from_min_size(
                            pos2(0.0, place as f32 * HEIGHT),
                            vec2(400.0, HEIGHT),
                        );
                        let row = arriving.row(ui, index);
                        let id = Id::unique(("row", index));
                        if ui.interact(rect, id, Sense::click()).clicked() {
                            clicked.push(index);
                        }
                        ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
                        if let Some(row) = row {
                            row.end(ui);
                        }
                    }
                    arriving.end(ui.ctx());
                }
                page_drawn(ui.ctx(), page);
            });
            output.textures_delta.clear();
            let rows = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    Shape::Rect(rect) if rect.rect.width() == 400.0 => Some((
                        clipped.transform_after_tessellation.translation.y,
                        rect.fill.a(),
                    )),
                    _ => None,
                })
                .collect();
            let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            Drawn {
                rows,
                clicked,
                more: delay.is_zero(),
            }
        }

        fn rest(&mut self, page: &Page, rows: std::ops::Range<usize>) {
            for _ in 0..40 {
                self.frame(page, rows.clone(), vec![]);
            }
        }
    }

    fn album(id: &str) -> Page {
        Page::Album(id.to_string())
    }

    #[test]
    fn the_first_songs_rise_in_one_after_another_and_then_rest() {
        let mut stand = Stand::new(false);
        let page = album("one");
        stand.rest(&page, 0..0);
        let first = stand.frame(&page, 0..10, vec![]);
        assert!(
            first
                .rows
                .iter()
                .all(|(below, alpha)| *below > 0.0 && *alpha > 0 && *alpha < 255),
            "{:?}",
            first.rows
        );
        assert!(first.more);
        assert_eq!(first.rows.len(), 10);
        stand.frame(&page, 0..10, vec![]);
        stand.frame(&page, 0..10, vec![]);
        let part = stand.frame(&page, 0..10, vec![]).rows;
        assert!(
            part.windows(2).all(|pair| pair[0].0 <= pair[1].0),
            "the top rows lead: {part:?}"
        );
        assert!(part[0].0 < part[9].0);
        // Well inside half a second.
        for _ in 0..26 {
            stand.frame(&page, 0..10, vec![]);
        }
        assert!(stand.frame(&page, 0..10, vec![]).at_rest());
    }

    /// Other rows scrolled in, another order, a refresh that empties the page
    /// for a moment, and another page in between: nothing arrives again.
    #[test]
    fn rows_arrive_only_once() {
        let mut stand = Stand::new(false);
        let (one, two) = (album("one"), album("two"));
        stand.rest(&one, 0..0);
        stand.frame(&one, 0..10, vec![]);
        // Scrolled while they arrive: the rows that were not there are still.
        let scrolled = stand.frame(&one, 5..15, vec![]).rows;
        assert!(scrolled[..5].iter().all(|row| row.0 > 0.0));
        assert!(scrolled[5..].iter().all(|row| *row == (0.0, 255)));
        stand.rest(&one, 0..10);

        assert!(stand.frame(&one, 20..30, vec![]).at_rest(), "scrolled");
        stand.rest(&one, 0..0);
        assert!(stand.frame(&one, 0..10, vec![]).at_rest(), "refreshed");
        stand.rest(&two, 0..0);
        assert!(!stand.frame(&two, 0..10, vec![]).at_rest());
        // The other page asked for this frame, so here only the rows can tell.
        let back = stand.frame(&one, 0..10, vec![]).rows;
        assert!(back.iter().all(|row| *row == (0.0, 255)), "come back to");
        assert!(stand.frame(&one, 0..10, vec![]).at_rest(), "and still");
    }

    /// A page left while its rows arrive, for one that is still loading, is
    /// at rest when it is come back to, however soon.
    #[test]
    fn a_brief_visit_to_a_loading_page_ends_an_arrival() {
        let mut stand = Stand::new(false);
        let (one, two) = (album("one"), album("two"));
        stand.rest(&one, 0..0);
        assert!(!stand.frame(&one, 0..10, vec![]).at_rest());
        stand.frame(&two, 0..0, vec![]);
        let back = stand.frame(&one, 0..10, vec![]).rows;
        assert!(back.iter().all(|row| *row == (0.0, 255)), "{back:?}");
    }

    /// A page opened with its songs at hand comes in as a page, not as rows.
    #[test]
    fn songs_at_hand_do_not_arrive() {
        let mut stand = Stand::new(false);
        stand.rest(&album("one"), 0..10);
        assert!(stand.frame(&album("two"), 0..10, vec![]).at_rest());
    }

    #[test]
    fn with_less_motion_rows_are_simply_there() {
        let mut stand = Stand::new(true);
        let page = album("one");
        stand.rest(&page, 0..0);
        assert!(stand.frame(&page, 0..10, vec![]).at_rest());
    }

    #[test]
    fn a_row_takes_a_click_while_it_arrives() {
        let mut stand = Stand::new(false);
        let page = album("one");
        // The bottom edge of the second row, which its picture has yet to
        // reach.
        let at = pos2(200.0, 2.0 * HEIGHT - 1.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        stand.rest(&page, 0..0);
        stand.frame(&page, 0..10, vec![egui::Event::PointerMoved(at)]);
        stand.frame(&page, 0..10, vec![button(true)]);
        let released = stand.frame(&page, 0..10, vec![button(false)]);
        assert_eq!(released.clicked, [1]);
        assert!(!released.at_rest(), "still on its way");
    }
}
