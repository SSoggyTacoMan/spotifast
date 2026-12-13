//! Rows that glide to their new places when a list's order changes, instead
//! of jumping: a short ease with no overshoot and no fade, so two titles
//! never draw over each other for long and nothing blinks. A row that is new
//! to the list simply appears. The idea comes from BitChord's
//! `PlayerQueue.kt`. Used by the Next up card, the Up Next page and the queue
//! panel.

use std::collections::HashMap;

use egui::{Id, Rect, Ui, UiBuilder, pos2, vec2};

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

/// One list's rows over a frame: [`Glide::row`] for each, then
/// [`Glide::place`] to draw it, [`Glide::end`] once the list is drawn.
pub(crate) struct Glide {
    key: Id,
    now: f64,
    reduced: bool,
    before: HashMap<String, Place>,
    after: HashMap<String, Place>,
    seen: HashMap<String, usize>,
    moving: bool,
}

/// What [`Glide::row`] hands back for [`Glide::place`].
pub(crate) struct Row {
    offset: f32,
    /// The row's own id, from the list and its queue entry, so its widgets
    /// keep their ids when rows before it come or go.
    id: Id,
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
    pub(crate) fn row(&mut self, uri: &str, slot: usize, height: f32) -> Row {
        // A uri already seen this frame only needs its count bumped: the
        // lookup borrows the key, so no string is built for it.
        let seen = match self.seen.get_mut(uri) {
            Some(seen) => {
                let n = *seen;
                *seen += 1;
                n
            }
            None => {
                self.seen.insert(uri.to_owned(), 1);
                0
            }
        };
        self.row_at(uri, seen, slot, height)
    }

    /// [`Glide::row`] for a list that already knows which copy of the song
    /// each row is (`occurrence`, counted from the top), as the queue does:
    /// no per-frame counting map, and the caller passes the uri straight
    /// through without building a key string first.
    pub(crate) fn row_at(&mut self, uri: &str, occurrence: usize, slot: usize, height: f32) -> Row {
        let id = format!("{uri}#{occurrence}");
        let mut place = next_place(self.before.get(&id).copied(), slot, height, self.now);
        if self.reduced {
            // Settled where it is: no glide to resume if reduced motion is
            // turned off, while the slot still lets a later move animate.
            place.from = 0.0;
        }
        let offset = place.offset(self.now);
        self.moving |= offset.abs() > 0.05;
        let row_id = self.key.with(&id);
        self.after.insert(id, place);
        Row { offset, id: row_id }
    }

    /// Draws a row with `add` where its glide has it, click targets and all.
    /// The list's cursor still moves on by the row's own height, and the row
    /// keeps the list's clip rectangle. A placed row's ui takes the row's
    /// own id rather than one counted in drawing order, so hover, focus and
    /// clicks stay with the entry when an earlier row is removed.
    pub(crate) fn place<R>(ui: &mut Ui, row: Option<&Row>, add: impl FnOnce(&mut Ui) -> R) -> R {
        let offset = row.map_or(0.0, |row| row.offset);
        let top = ui.cursor().top();
        let max = ui.max_rect();
        let rect = Rect::from_min_max(
            pos2(max.left(), top + offset),
            pos2(max.right(), max.bottom().max(top) + offset),
        );
        let builder = UiBuilder::new().max_rect(rect).layout(*ui.layout());
        let builder = match row {
            Some(row) => builder.scope_id(row.id),
            None => builder.id_salt("glide-row"),
        };
        let mut child = ui.new_child(builder);
        let inner = add(&mut child);
        let used = child.min_rect();
        let height = (used.bottom() - (top + offset)).max(0.0);
        ui.allocate_space(vec2(ui.available_width(), height));
        inner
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

    /// A row's ui id comes from its entry, not from how many rows were
    /// drawn before it, so removing an earlier row keeps it.
    #[test]
    fn a_rows_id_survives_an_earlier_row_leaving() {
        let ctx = egui::Context::default();
        let key = Id::unique("glide-ids");
        let mut ids = Vec::new();
        for (frame, rows) in [vec!["a", "b"], vec!["b"]].into_iter().enumerate() {
            let input = egui::RawInput {
                time: Some(frame as f64),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let mut glide = Glide::begin(ui, key, true);
                for (slot, uri) in rows.iter().enumerate() {
                    let row = glide.row(uri, slot, 48.0);
                    let id = Glide::place(ui, Some(&row), |ui| ui.unique_id());
                    if *uri == "b" {
                        ids.push(id);
                    }
                }
                glide.end(ui);
            });
            output.textures_delta.clear();
        }
        assert_eq!(ids[0], ids[1]);
    }

    #[test]
    fn reduced_motion_stores_a_settled_place_that_can_glide_later() {
        let ctx = egui::Context::default();
        let key = Id::unique("glide-test");
        let mut out = Vec::new();
        for (frame, (slot, reduced)) in [(2, false), (1, true), (0, false)].into_iter().enumerate()
        {
            let input = egui::RawInput {
                time: Some(frame as f64),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let mut glide = Glide::begin(ui, key, reduced);
                out.push(glide.row("a", slot, 48.0).offset);
                let stored = glide.after["a#0"];
                if reduced {
                    assert_eq!((stored.slot, stored.from), (1, 0.0), "settled, slot kept");
                }
                glide.end(ui);
            });
            output.textures_delta.clear();
        }
        assert_eq!(out[1], 0.0, "no glide while reduced");
        assert_eq!(out[2], 48.0, "the next move glides from the settled slot");
    }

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
