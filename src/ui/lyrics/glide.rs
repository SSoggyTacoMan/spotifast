//! Rows that glide to their new places when a list's order changes, instead
//! of jumping: a short ease with no overshoot and no fade, so two titles
//! never draw over each other for long and nothing blinks. A row that is new
//! to the list simply appears. The idea comes from BitChord's
//! `PlayerQueue.kt`. Used by the Next up card, the Up Next page and the queue
//! panel.

use std::collections::HashMap;

use egui::emath::TSTransform;
use egui::{Id, Ui, vec2};

/// How long a row takes to reach its new place.
const GLIDE_S: f64 = 0.26;

/// Where one row was, and the glide it is on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    slot: usize,
    /// The offset, in points, the glide started from.
    from: f32,
    since: f64,
}

impl Place {
    fn offset(&self, now: f64) -> f32 {
        let t = ((now - self.since) / GLIDE_S).clamp(0.0, 1.0) as f32;
        self.from * (1.0 - t).powi(3)
    }
}

/// One list's rows over a frame: [`Glide::row`] before drawing each,
/// [`Glide::moved`] after, [`Glide::end`] once the list is drawn.
pub(crate) struct Glide {
    key: Id,
    now: f64,
    reduced: bool,
    before: HashMap<String, Place>,
    after: HashMap<String, Place>,
    seen: HashMap<String, usize>,
    moving: bool,
}

/// What [`Glide::row`] hands back for [`Glide::moved`].
pub(crate) struct Row {
    layer: egui::LayerId,
    start: egui::layers::ShapeIdx,
    offset: f32,
}

impl Glide {
    pub(crate) fn begin(ui: &Ui, key: Id, reduced: bool) -> Self {
        Self {
            key,
            now: ui.input(|input| input.time),
            reduced,
            before: ui.data(|data| data.get_temp(key)).unwrap_or_default(),
            after: HashMap::new(),
            seen: HashMap::new(),
            moving: false,
        }
    }

    /// Notes that the row for `uri` is drawn at `slot`, rows of `height`
    /// apart, before it is drawn. A song queued twice is told apart by
    /// which time it is.
    pub(crate) fn row(&mut self, ui: &Ui, uri: &str, slot: usize, height: f32) -> Row {
        let seen = self.seen.entry(uri.to_owned()).or_default();
        let id = format!("{uri}#{seen}");
        *seen += 1;
        let place = next_place(self.before.get(&id).copied(), slot, height, self.now);
        let offset = if self.reduced {
            0.0
        } else {
            place.offset(self.now)
        };
        self.moving |= offset.abs() > 0.05;
        self.after.insert(id, place);
        let layer = ui.layer_id();
        let start = ui.ctx().graphics(|graphics| {
            graphics
                .get(layer)
                .map_or(egui::layers::ShapeIdx(0), egui::layers::PaintList::next_idx)
        });
        Row {
            layer,
            start,
            offset,
        }
    }

    /// Moves what was drawn for `row` to where its glide has it.
    pub(crate) fn moved(&self, ui: &Ui, row: Row) {
        if row.offset == 0.0 {
            return;
        }
        let shift = TSTransform::from_translation(vec2(0.0, row.offset));
        ui.ctx().graphics_mut(|graphics| {
            let list = graphics.entry(row.layer);
            let end = list.next_idx();
            list.transform_range(row.start, end, shift);
        });
    }

    /// Keeps the rows drawn this frame for the next, forgetting the rest.
    pub(crate) fn end(self, ui: &Ui) {
        if self.moving {
            ui.ctx().request_repaint();
        }
        ui.data_mut(|data| data.insert_temp(self.key, self.after));
    }
}

/// A row's place this frame from its place last frame: a new glide from
/// wherever it shows now when its slot changed, else the glide it was on.
fn next_place(before: Option<Place>, slot: usize, height: f32, now: f64) -> Place {
    match before {
        None => Place {
            slot,
            from: 0.0,
            since: now,
        },
        Some(place) if place.slot == slot => place,
        Some(place) => Place {
            slot,
            from: place.offset(now) + (place.slot as f32 - slot as f32) * height,
            since: now,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_row_appears_in_place() {
        let place = next_place(None, 3, 48.0, 10.0);
        assert_eq!(place.offset(10.0), 0.0);
    }

    #[test]
    fn a_row_moving_up_starts_where_it_was_and_settles() {
        let was = next_place(None, 2, 48.0, 0.0);
        let now = next_place(Some(was), 1, 48.0, 5.0);
        assert_eq!(now.offset(5.0), 48.0, "drawn where it was");
        let half = now.offset(5.0 + GLIDE_S / 2.0);
        assert!(
            half > 0.0 && half < 48.0 * 0.2,
            "mostly there by half time: {half}"
        );
        assert_eq!(now.offset(5.0 + GLIDE_S), 0.0);
        assert_eq!(now.offset(100.0), 0.0, "no overshoot or drift");
    }

    #[test]
    fn a_row_moved_again_mid_glide_starts_from_where_it_shows() {
        let was = next_place(None, 2, 48.0, 0.0);
        let first = next_place(Some(was), 1, 48.0, 1.0);
        let shown = first.offset(1.1);
        let second = next_place(Some(first), 0, 48.0, 1.1);
        assert!((second.offset(1.1) - (shown + 48.0)).abs() < 1e-4);
    }

    #[test]
    fn an_unmoved_row_keeps_its_glide() {
        let was = next_place(None, 2, 48.0, 0.0);
        let moving = next_place(Some(was), 1, 48.0, 1.0);
        assert_eq!(next_place(Some(moving), 1, 48.0, 1.1), moving);
    }
}
