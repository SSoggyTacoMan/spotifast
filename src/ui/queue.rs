//! The playback queue, as a page or as a side panel.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Align, Layout, Rect, UiBuilder};

use crate::api::models::PlayableItem;
use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::{Action, DragTrack, Loadable, QueueTab, RowContext};
use crate::theme::{self, Icon};

use super::lyrics::glide::Glide;
use super::widgets::{self, TrackRow};

pub fn page(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.add_space(8.0);
    // The queue refreshes on track changes, additions, and while visible.
    let offer_save = !app.queue_playlist_uris().is_empty();
    ui.horizontal(|ui| {
        theme::text(
            ui,
            gettext(app.locale, "Queue"),
            theme::bold(28.0),
            palette.text,
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if save_button(ui, &palette, offer_save, app.locale) {
                app.actions.push(Action::SaveQueueAsPlaylist);
            }
        });
    });
    ui.add_space(12.0);
    contents(app, ui, false);
}

/// The Queue panel, open.
#[cfg(test)]
pub fn side_panel(app: &mut App, ui: &mut egui::Ui) {
    sliding_side_panel(app, ui, true);
}

/// The Queue panel, sliding in as `open` turns on and out as it turns off.
pub fn sliding_side_panel(app: &mut App, ui: &mut egui::Ui, open: bool) {
    let palette = app.palette;
    let fit = super::yielding_panel(
        ui,
        "queue-panel",
        theme::SIDE_PANEL_MIN_WIDTH..=560.0,
        app.settings.queue_width,
        ui.available_width() - super::topbar::least_width(ui.ctx()),
    );
    let panel = egui::Panel::right("queue-panel")
        .resizable(true)
        .default_size(app.settings.queue_width)
        .size_range(fit.range.clone())
        .show_separator_line(false);
    let Some(response) = super::sliding_panel(
        ui,
        "queue-panel",
        open,
        fit.width,
        panel,
        super::side_panel_frame(palette.window, 12),
        |ui| {
            super::side_panel_card(ui, palette.panel, 12);
            let window_controls = super::window_controls_reservation(
                ui.ctx(),
                app.show_queue_panel,
                app.show_now_playing_panel,
                ui.available_width(),
            );
            ui.add_space(window_controls.queue_top);
            // Measure buttons first and give the remaining width to the chips.
            // Without `shrink_left`, wrapped chips can overlap the close button.
            let tab = app.queue_tab;
            let offer_save = tab == QueueTab::Queue && !app.queue_playlist_uris().is_empty();
            let mut picked = None;
            let mut close = false;
            let mut save = false;
            egui::Sides::new().shrink_left().show(
                ui,
                |ui| {
                    ui.add_space(4.0);
                    picked = widgets::chips(
                        ui,
                        &palette,
                        &[
                            (QueueTab::Queue, &gettext(app.locale, "Queue")),
                            (QueueTab::Recents, &gettext(app.locale, "Recent")),
                        ],
                        tab,
                    );
                },
                |ui| {
                    close = theme::icon_button(
                        ui,
                        Icon::X,
                        18.0,
                        palette.secondary,
                        palette.text,
                        &gettext(app.locale, "Close"),
                    )
                    .clicked();
                    save = save_button(ui, &palette, offer_save, app.locale);
                },
            );
            if let Some(tab) = picked {
                app.actions.push(Action::SetQueueTab(tab));
            }
            if close {
                app.actions.push(Action::ToggleQueuePanel);
            }
            if save {
                app.actions.push(Action::SaveQueueAsPlaylist);
            }
            ui.add_space(8.0);
            // Lazy load recents when tab becomes visible.
            if app.queue_tab == QueueTab::Recents
                && !app.recents.loading
                && !app.recents.complete
                && app.recents.items.is_empty()
                && app.recents.error.is_none()
            {
                app.actions.push(Action::LoadMoreRecents);
            }
            crate::autoscroll::show(
                ui,
                "queue-panel-scroll",
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    // Keep rows and headings clear of the scroll bar.
                    .content_margin(egui::Margin {
                        left: 0,
                        right: 12,
                        top: 0,
                        bottom: 0,
                    }),
                egui::Vec2b::new(false, true),
                |ui| match app.queue_tab {
                    QueueTab::Queue => contents(app, ui, true),
                    QueueTab::Recents => recents_contents(app, ui),
                },
            );
        },
    ) else {
        return;
    };
    let width = response.response.rect.width();
    // Adopt the drawn width only from the person's own drag. The panel
    // also draws clamped copies of widths chosen elsewhere (the
    // fullscreen column shares this setting below the panel minimum),
    // and those must never overwrite the remembered width.
    if (width - app.settings.queue_width).abs() > 1.0 && super::panel_dragged(ui, "queue-panel") {
        app.settings.queue_width = width;
        app.actions.push(Action::SettingsChanged);
    }
}

/// Fullscreen queue column width bounds, shared with the lyrics layout
/// so both agree without duplicating numbers.
pub(crate) const FULLSCREEN_COLUMN_MIN: f32 = 240.0;
pub(crate) const FULLSCREEN_COLUMN_MAX: f32 = 380.0;

/// The column width a drag gesture works from: the drawn width, not the
/// saved one. The saved side-panel width can sit outside this column's
/// range, and starting there would swallow the first movement back
/// inside it.
pub(crate) fn fullscreen_column_drag_width(saved: f32, delta_x: f32) -> f32 {
    let drawn = saved.clamp(FULLSCREEN_COLUMN_MIN, FULLSCREEN_COLUMN_MAX);
    (drawn - delta_x).clamp(FULLSCREEN_COLUMN_MIN, FULLSCREEN_COLUMN_MAX)
}

/// The queue as the right column of lyrics fullscreen: the same rows as
/// the side panel, without the resizable panel chrome. The caller provides
/// the rect; everything here draws inside it.
pub fn fullscreen_column(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    // Drag strip on the column's left edge: same persisted width the side
    // panel uses, so both follow each resize. Explicit id, stable across
    // frames for the whole drag gesture.
    let strip = egui::Rect::from_min_size(
        egui::pos2(ui.max_rect().left() - 4.0, ui.max_rect().top()),
        egui::vec2(8.0, ui.max_rect().height()),
    );
    let grip = ui.interact(
        strip,
        egui::Id::unique("queue-column-resize"),
        // Pointer only, so Tab does not stop on a strip nobody can see.
        egui::Sense::DRAG,
    );
    if grip.hovered() || grip.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
    }
    // Gutter between the divider and the content, mirroring the side
    // panel's frame margin, so headings never touch the edge.
    let mut inner = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(
        egui::pos2(ui.max_rect().left() + 12.0, ui.max_rect().top()),
        ui.max_rect().max,
    )));
    let ui = &mut inner;
    // The handle stays invisible until hovered, then fades a slim edge in:
    // the theme text color, so it reads white on dark and black on bright.
    let show = ui.ctx().animate_value_with_time(
        egui::Id::unique("queue-column-edge"),
        if grip.hovered() || grip.dragged() {
            1.0
        } else {
            0.0
        },
        0.15,
    );
    if show > 0.0 {
        ui.painter().vline(
            strip.center().x,
            strip.y_range(),
            egui::Stroke::new(1.0, palette.text.linear_multiply(show)),
        );
    }
    if grip.dragged() {
        let width = fullscreen_column_drag_width(app.settings.queue_width, grip.drag_delta().x);
        if (width - app.settings.queue_width).abs() > 0.5 {
            app.settings.queue_width = width;
            app.actions.push(Action::SettingsChanged);
        }
    }
    let tab = app.queue_tab;
    let offer_save = tab == QueueTab::Queue && !app.queue_playlist_uris().is_empty();
    let mut picked = None;
    let mut close = false;
    let mut save = false;
    egui::Sides::new().shrink_left().show(
        ui,
        |ui| {
            ui.add_space(4.0);
            picked = widgets::chips(
                ui,
                &palette,
                &[
                    (QueueTab::Queue, &gettext(app.locale, "Queue")),
                    (QueueTab::Recents, &gettext(app.locale, "Recent")),
                ],
                tab,
            );
        },
        |ui| {
            close = theme::icon_button(
                ui,
                Icon::X,
                18.0,
                palette.secondary,
                palette.text,
                &gettext(app.locale, "Close"),
            )
            .clicked();
            save = save_button(ui, &palette, offer_save, app.locale);
        },
    );
    if let Some(tab) = picked {
        app.actions.push(Action::SetQueueTab(tab));
    }
    if close {
        app.actions.push(Action::ToggleQueuePanel);
    }
    if save {
        app.actions.push(Action::SaveQueueAsPlaylist);
    }
    ui.add_space(8.0);
    // Lazy load recents when tab becomes visible.
    if app.queue_tab == QueueTab::Recents
        && !app.recents.loading
        && !app.recents.complete
        && app.recents.items.is_empty()
        && app.recents.error.is_none()
    {
        app.actions.push(Action::LoadMoreRecents);
    }
    crate::autoscroll::show(
        ui,
        "queue-fullscreen-scroll",
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            // Keep rows and headings clear of the scroll bar.
            .content_margin(egui::Margin {
                left: 0,
                right: 12,
                top: 0,
                bottom: 0,
            }),
        egui::Vec2b::new(false, true),
        |ui| match app.queue_tab {
            QueueTab::Queue => contents(app, ui, true),
            QueueTab::Recents => recents_contents(app, ui),
        },
    );
}

/// Saves the current and upcoming queue as a playlist.
fn save_button(
    ui: &mut egui::Ui,
    palette: &crate::theme::Palette,
    offer: bool,
    locale: Locale,
) -> bool {
    offer
        && theme::icon_button(
            ui,
            Icon::ListPlus,
            18.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "Save as a playlist"),
        )
        .clicked()
}

/// Clears manual rows from the active local queue.
fn clear_button(app: &mut App, ui: &mut egui::Ui) {
    if !app.can_clear_queue() {
        return;
    }
    let palette = app.palette;
    if theme::icon_button(
        ui,
        Icon::Trash,
        18.0,
        palette.secondary,
        palette.text,
        &gettext(app.locale, "Clear queue"),
    )
    .clicked()
    {
        app.actions.push(Action::ClearQueue);
    }
}

/// A song was dropped on the queue this frame: the primary button was
/// released while a drag was over the given rect.
fn queue_drop(ui: &egui::Ui, rect: egui::Rect) -> Option<Arc<DragTrack>> {
    if ui.rect_contains_pointer(rect)
        && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
    {
        egui::DragAndDrop::take_payload::<DragTrack>(ui.ctx())
    } else {
        None
    }
}

/// Space below the now-playing row and below Playing next, before the next
/// section's heading.
const SECTION_GAP: f32 = 14.0;

fn contents(app: &mut App, ui: &mut egui::Ui, compact: bool) {
    let palette = app.palette;
    // Neither the Web API nor librespot can reorder or insert into a live
    // remote queue, so without local playback active a song dropped from
    // elsewhere just appends, same as the "Add to queue" menu item.
    let reorderable = app.queue_locally_reorderable();
    if !reorderable
        && let Some(track) = queue_drop(ui, ui.clip_rect())
        // A row of the queue itself is queued already and cannot move
        // here, so appending it would only queue the song a second time.
        && !track.from_queue
    {
        app.actions.push(Action::QueueMany {
            songs: track
                .items
                .iter()
                .map(|item| (item.uri().to_string(), item.name().to_string()))
                .collect(),
        });
    }
    let loading = match &app.queue {
        Loadable::Loaded(_) => false,
        Loadable::Loading | Loadable::NotLoaded => true,
        Loadable::Failed(error) => {
            let error = error.clone();
            widgets::error_state(ui, app, &error, Some(crate::model::Page::Queue));
            return;
        }
    };
    let mut now_owned = None;
    let now = app.frame_now_or_owned(&mut now_owned);
    // Prefer the player's current track because the Web API can lag after a
    // skip. The queued item is cloned only when it is the one shown.
    let current: Option<PlayableItem> = match now {
        Some(now) => {
            let queued_is_now = app.queue.get().is_some_and(|queue| {
                queue
                    .currently_playing
                    .as_ref()
                    .is_some_and(|item| item.uri() == now.uri)
            });
            if queued_is_now {
                app.queue
                    .get()
                    .and_then(|queue| queue.currently_playing.clone())
            } else {
                app.now_playing_item()
            }
        }
        None => app
            .queue
            .get()
            .and_then(|queue| queue.currently_playing.clone()),
    };
    // Where the songs come from, above the song itself. A radio has no
    // page, so its name is plain text.
    if let Some(from) = app.playing_from().filter(|_| current.is_some()) {
        ui.horizontal(|ui| {
            theme::text(
                ui,
                gettext(app.locale, "Playing from"),
                theme::regular(13.0),
                palette.secondary,
            );
            match from.page {
                Some(page) => {
                    if theme::link(ui, from.name, theme::semibold(13.0), palette.text).clicked() {
                        app.actions.push(Action::Open(page));
                    }
                }
                None => {
                    theme::text(ui, from.name, theme::semibold(13.0), palette.text);
                }
            }
            // The DJ button beside the DJ, as in the player bar.
            if app.dj_set_button().is_some() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (cell, _) =
                        ui.allocate_exact_size(egui::vec2(34.0, 22.0), egui::Sense::hover());
                    let id = ui.scope_id().with("queue-dj-set");
                    super::player_bar::dj_button(app, ui, id, cell);
                });
            }
        });
        ui.add_space(10.0);
    }
    if let Some(current) = current.as_ref() {
        theme::text(
            ui,
            gettext(app.locale, "Now playing"),
            theme::semibold(14.0),
            palette.text,
        );
        ui.add_space(4.0);
        let row_top = ui.cursor().top();
        let context = RowContext::Uris(Arc::from([current.uri().to_string()]));
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index: 0,
                number: Some(1),
                item: current,
                context: &context,
                show_cover: true,
                show_album: !compact,
                added_at: None,
                added_by: None,
                added_by_id: None,
                show_added_by: false,
                show_plays: false,
                compact,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
                occurrence: None,
            },
        );
        // With Playing next still empty, Spotify's drop line sits under the
        // playing song: the lower half of its row starts Playing next. Next
        // up below stays out of reach.
        let row_bottom = ui.cursor().top();
        if reorderable
            && app.queued_rows_len() == 0
            && !queue_is_empty(app)
            // A row dragged out of Playing next is not a new song for it.
            && egui::DragAndDrop::payload::<DragTrack>(ui.ctx())
                .is_some_and(|track| !matches!(&track.from, Some((origin, _)) if origin == "queue"))
        {
            let slot = egui::Rect::from_min_max(
                egui::pos2(ui.clip_rect().left(), (row_top + row_bottom) / 2.0),
                egui::pos2(ui.clip_rect().right(), row_bottom),
            );
            if ui.rect_contains_pointer(slot) {
                ui.painter().hline(
                    ui.max_rect().x_range().shrink(8.0),
                    row_bottom,
                    egui::Stroke::new(2.0, palette.accent),
                );
                if let Some(track) = queue_drop(ui, slot) {
                    app.actions.push(Action::InsertInQueue {
                        items: track.items.clone(),
                        position: 0,
                    });
                }
            }
        }
        ui.add_space(SECTION_GAP);
    }
    if loading {
        awaited_queue(app, ui, compact, current.is_some());
        return;
    }
    if queue_is_empty(app) {
        // Nothing queued at all yet: the only slot a drop could land on is
        // the first one.
        if reorderable
            && let Some(track) = queue_drop(ui, ui.clip_rect())
            // A queue row still held once the queue has emptied is the
            // song that just started, not a song to queue again.
            && !track.from_queue
        {
            app.actions.push(Action::InsertInQueue {
                items: track.items.clone(),
                position: 0,
            });
        }
        // The DJ picks each song as it goes, so its queue is often empty
        // and that is not a gap to fill.
        let (title, body) = if app.dj().session {
            (
                gettext(app.locale, "The DJ picks what plays next"),
                gettext(app.locale, "Songs you queue still play first."),
            )
        } else {
            (
                gettext(app.locale, "Nothing queued"),
                gettext(app.locale, "Queued songs appear here."),
            )
        };
        widgets::empty_state(ui, &palette, Icon::ListVideo, &title, &body);
        return;
    }
    let row_height = if compact {
        theme::COMPACT_ROW_HEIGHT
    } else {
        theme::ROW_HEIGHT
    };
    let queue_len = app.queue.get().map(|queue| queue.queue.len()).unwrap_or(0);
    // One pass for every row's glide key; built once per frame for both
    // sections below.
    let counts = app
        .queue
        .get()
        .map(|queue| glide_counts(&queue.queue))
        .unwrap_or_default();
    // The user's own songs get their own section on top; the playing
    // context's rows follow under the usual heading. One numbering runs
    // through both, because that is the order things play.
    let queued_len = app.queued_rows_len().min(queue_len);
    if queued_len > 0 {
        // The trash sits with the songs it removes: only this section is
        // the user's to clear, the context below plays itself.
        ui.horizontal(|ui| {
            theme::text(
                ui,
                gettext(
                    app.locale,
                    // Translators: Songs added manually, before the current playlist or album continues.
                    "Playing next",
                ),
                theme::semibold(14.0),
                palette.text,
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clear_button(app, ui);
            });
        });
        ui.add_space(4.0);
        if reorderable && egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx()) {
            widgets::scroll_during_drag(ui);
        }
        let gap = ui.spacing().item_spacing.y;
        // Calculate the nearest drop slot from fixed row height because
        // virtualized rows are not all available during drawing.
        let list_top = ui.cursor().top();
        // Bound the hit test to Playing next's own rows and the space below
        // them, where the append-at-the-end slot sits. The scroll area's
        // clip rect also covers Next up below, which is never a drop target.
        let section_rect = egui::Rect::from_min_max(
            egui::pos2(ui.clip_rect().left(), list_top),
            egui::pos2(
                ui.clip_rect().right(),
                list_top + queued_len as f32 * (row_height + gap) + SECTION_GAP,
            ),
        );
        let move_slot = reorderable
            .then(|| {
                let held = egui::DragAndDrop::payload::<DragTrack>(ui.ctx())?;
                // A queue row that carries no place to move from is a
                // Next up row, or one picked up while another device was
                // playing. It cannot move, and inserting it would queue a
                // second copy of its song, so it gets no slot.
                if held.from_queue && held.from.is_none() {
                    return None;
                }
                if !ui.rect_contains_pointer(section_rect) {
                    return None;
                }
                let pos = ui
                    .ctx()
                    .pointer_latest_pos()
                    .filter(|pos| section_rect.contains(*pos))?;
                let row = (pos.y - list_top) / (row_height + gap);
                (row >= 0.0).then(|| (row.round() as usize).min(queued_len))
            })
            .flatten();
        warm_queue_covers(ui, app, 0, queued_len, row_height + gap, compact);
        let mut glide = Glide::begin(ui, ui.scope_id().with("queue-glide"), app.motion.reduced());
        widgets::virtual_rows(ui, queued_len, row_height + gap, |ui, index| {
            let width = ui.available_width();
            let shift = ui.ctx().animate_value_with_time(
                ui.scope_id().with(("queue-move-shift", index)),
                match move_slot {
                    Some(slot) if index < slot => -4.0,
                    Some(_) => 4.0,
                    None => 0.0,
                },
                crate::motion::seconds(ui.ctx(), 0.12),
            );
            let placed = app
                .queue
                .get()
                .and_then(|queue| queue.queue.get(index))
                .map(|item| glide.row_at(item.uri(), counts[index], index, row_height + gap));
            // Placed before drawing, so the row's click targets follow the
            // glide as well as its paint.
            Glide::place(ui, placed.as_ref(), |ui| {
                queue_row(app, ui, index, compact, shift, counts[index]);
            });
            ui.allocate_space(egui::vec2(width, gap));
        });
        glide.end(ui);
        if let Some(slot) = move_slot {
            let y = list_top + slot as f32 * (row_height + gap);
            ui.painter().hline(
                ui.max_rect().x_range().shrink(8.0),
                y,
                egui::Stroke::new(2.0, palette.accent),
            );
            if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                && let Some(track) = egui::DragAndDrop::take_payload::<DragTrack>(ui.ctx())
            {
                match track.from.as_ref() {
                    Some((origin, from)) if origin == "queue" => {
                        let from = *from as usize;
                        let uri = track.items[0].uri();
                        // Playback can advance mid-drag and shift queue
                        // indices; trust the recorded one only if it still
                        // names the dragged song, otherwise find where that
                        // song actually sits now. Not there at all means it
                        // left the queue, so there is nothing left to move.
                        let from = if app.manual_queue.get(from).map(String::as_str) == Some(uri) {
                            Some(from)
                        } else {
                            app.manual_queue.iter().position(|queued| queued == uri)
                        };
                        // A row dropped back on its own edges moves nothing.
                        if let Some(from) = from
                            && slot != from
                            && slot != from + 1
                        {
                            app.actions.push(Action::MoveInQueue { from, to: slot });
                        }
                    }
                    _ => {
                        app.actions.push(Action::InsertInQueue {
                            items: track.items.clone(),
                            position: slot,
                        });
                    }
                }
            }
        }
        ui.add_space(SECTION_GAP);
    }
    // With Playing next empty, the panel holds no drop target at all: every
    // row on it belongs to Next up, which plays from the context and is never
    // rewritten. The player bar's Queue button still takes the drop.
    if queue_len > queued_len {
        theme::text(
            ui,
            next_up_heading(app),
            theme::semibold(14.0),
            palette.text,
        );
        if let Some(song) = dj_next_set_song(app, queued_len) {
            // Translators: {song} is the first song of the DJ's next set.
            let note =
                gettext(app.locale, "The next set starts with {song}").replace("{song}", &song);
            theme::text(ui, note, theme::regular(13.0), palette.secondary);
        }
        ui.add_space(4.0);
        let unqueued = queue_len - queued_len;
        warm_queue_covers(ui, app, queued_len, unqueued, row_height, compact);
        let mut glide = Glide::begin(
            ui,
            ui.scope_id().with("next-up-glide"),
            app.motion.reduced(),
        );
        widgets::virtual_rows(ui, queue_len - queued_len, row_height, |ui, index| {
            let placed = app
                .queue
                .get()
                .and_then(|queue| queue.queue.get(queued_len + index))
                .map(|item| {
                    glide.row_at(item.uri(), counts[queued_len + index], index, row_height)
                });
            Glide::place(ui, placed.as_ref(), |ui| {
                queue_row(
                    app,
                    ui,
                    queued_len + index,
                    compact,
                    0.0,
                    counts[queued_len + index],
                );
            });
        });
        glide.end(ui);
    }
}

/// The name of the song the DJ's next set starts with, when the engine has
/// one ready and it is the row the queue shows there: the set's rows come
/// after the songs queued by hand.
fn dj_next_set_song(app: &App, queued_len: usize) -> Option<String> {
    let next = app
        .local
        .dj_next_set
        .as_ref()
        .filter(|_| app.dj().session)?;
    let row = queued_len + next.consumed.len().checked_sub(1)?;
    let item = app.queue.get()?.queue.get(row)?;
    (item.uri() == next.uri).then(|| item.name().to_owned())
}

/// Spotify's heading over the songs to come names the context they come
/// from.
fn next_up_heading(app: &App) -> String {
    match app.playing_from() {
        Some(from) => gettext(app.locale, "Next from {context}").replace("{context}", &from.name),
        None => gettext(
            app.locale,
            // Translators: Upcoming songs from the current playlist or album, after manually queued songs.
            "Next up",
        )
        .into_owned(),
    }
}

/// The rest of a queue that is still loading, under the song the player
/// already told of, or a row for that song when it has not: the headings
/// as they will read, and bars where the songs will be.
fn awaited_queue(app: &App, ui: &mut egui::Ui, compact: bool, current_shown: bool) {
    let palette = app.palette;
    let parts = widgets::SongParts {
        cover: true,
        album: !compact,
        compact,
        ..Default::default()
    };
    if !current_shown {
        theme::text(
            ui,
            gettext(app.locale, "Now playing"),
            theme::semibold(14.0),
            palette.text,
        );
        ui.add_space(4.0);
        widgets::skeleton_songs(ui, &palette, 1, parts, 0.0);
        ui.add_space(SECTION_GAP);
    }
    theme::text(
        ui,
        next_up_heading(app),
        theme::semibold(14.0),
        palette.text,
    );
    ui.add_space(4.0);
    let response = widgets::skeleton_songs(ui, &palette, 8, parts, 0.0);
    widgets::loading_label(&response, app.locale);
}

/// The plays on their way, in the rows the Recents tab gives them.
fn awaited_recents(app: &App, ui: &mut egui::Ui, count: usize) {
    let parts = widgets::SongParts {
        cover: true,
        added: true,
        compact: true,
        ..Default::default()
    };
    let response = widgets::skeleton_songs(ui, &app.palette, count, parts, 0.0);
    widgets::loading_label(&response, app.locale);
}

fn queue_is_empty(app: &App) -> bool {
    app.queue.get().is_none_or(|queue| queue.queue.is_empty())
}

fn recents_contents(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    // Share the rows to avoid borrow issues while drawing. The rows are both
    // histories as one: what was played here, which Spotify is never told
    // about, and what Spotify knows of every other device.
    let items = Arc::clone(&app.recents_view);
    let loading = app.recents.loading;
    let error = app.recents.error.clone();
    let complete = app.recents.complete;
    let loaded_once = app.recents.loaded_once;

    if items.is_empty() {
        if loading {
            awaited_recents(app, ui, 8);
            return;
        }
        if let Some(err) = error {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                theme::icon(ui, Icon::CircleAlert, 16.0, palette.danger);
                theme::text(ui, &err, theme::regular(13.0), palette.secondary);
                if theme::soft_button(
                    ui,
                    &palette,
                    Some(Icon::Refresh),
                    &gettext(app.locale, "Retry"),
                    false,
                )
                .clicked()
                {
                    app.actions.push(Action::ReloadRecents);
                }
            });
            return;
        }
        if loaded_once {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Clock,
                &gettext(app.locale, "No recent plays"),
                &gettext(app.locale, "Played songs appear here."),
            );
        } else {
            awaited_recents(app, ui, 8);
        }
        return;
    }

    // Show error inline if we have items but also an error on next page.
    if let Some(err) = error {
        ui.horizontal(|ui| {
            theme::icon(ui, Icon::CircleAlert, 14.0, palette.danger);
            theme::text(ui, &err, theme::regular(12.0), palette.secondary);
            if theme::soft_button(
                ui,
                &palette,
                Some(Icon::Refresh),
                &gettext(app.locale, "Retry"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::LoadMoreRecents);
            }
        });
        ui.add_space(6.0);
    }

    let row_height = theme::COMPACT_ROW_HEIGHT;
    // Build PlayableItems on the fly; virtual_rows needs stable index.
    widgets::virtual_rows(ui, items.len(), row_height, |ui, index| {
        let entry = &items[index];
        // Need owned PlayableItem for track_row; clone track.
        let item = PlayableItem::Track(entry.track.clone());
        let context = RowContext::Uris(Arc::from([entry.track.uri.clone()]));
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index,
                number: None,
                item: &item,
                context: &context,
                show_cover: true,
                show_album: false,
                added_at: entry.played_at.as_deref(),
                added_by: None,
                added_by_id: None,
                show_added_by: false,
                show_plays: false,
                compact: true,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
                occurrence: None,
            },
        );
    });

    // Footer: loading more or load more trigger
    if loading {
        awaited_recents(app, ui, 3);
    } else if !complete {
        ui.add_space(8.0);
        // Auto-load when near end, plus manual button as fallback.
        let can_load = app.recents.can_load_more();
        // Check if scroll is near end (same heuristic as widgets::load_more_when_near_end)
        let clip = ui.clip_rect();
        let cursor = ui.cursor().top();
        if can_load && cursor - clip.bottom() < 900.0 {
            app.actions.push(Action::LoadMoreRecents);
        }
        if theme::soft_button(
            ui,
            &palette,
            Some(Icon::Refresh),
            &gettext(app.locale, "Load more"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::LoadMoreRecents);
        }
    }
}

/// The glide key of the queued song at `index`: its URI and which copy of it
/// this is, counted from the top of the queue. The rows are virtualized, so
/// counting only the rows drawn would renumber a song queued twice whenever
/// its first copy scrolled out of view.
#[cfg(test)]
fn glide_key(queue: &[PlayableItem], index: usize) -> Option<String> {
    let item = queue.get(index)?;
    Some(format!("{}@{}", item.uri(), glide_counts(queue)[index]))
}

/// For each row, how many times its song appears above it, in one pass over
/// the queue. Every visible row builds its glide key from this; counting
/// with a scan per row would be quadratic in the queue's length.
pub(super) fn glide_counts(queue: &[PlayableItem]) -> Vec<usize> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut counts = Vec::with_capacity(queue.len());
    for item in queue {
        let count = seen.entry(item.uri()).or_insert(0);
        counts.push(*count);
        *count += 1;
    }
    counts
}

/// Fetches the covers of the queue's songs a little past those on screen,
/// for the `count` rows from `first` on that one `virtual_rows` call lays out.
fn warm_queue_covers(
    ui: &egui::Ui,
    app: &App,
    first: usize,
    count: usize,
    row_height: f32,
    compact: bool,
) {
    let songs = app.queue.get().map(|queue| queue.queue.as_slice());
    widgets::warm_row_covers(ui, app, count, row_height, compact, |index| {
        songs?.get(first + index)
    });
}

/// One row of the queue, numbered and indexed by its place in the whole
/// queue, whichever section it sits in. `shift` parts rows around the slot
/// a dragged row would land in, in the "Playing next" section only.
fn queue_row(
    app: &mut App,
    ui: &mut egui::Ui,
    index: usize,
    compact: bool,
    shift: f32,
    occurrence: usize,
) {
    let Some(item) = app
        .queue
        .get()
        .and_then(|queue| queue.queue.get(index))
        .cloned()
    else {
        return;
    };
    widgets::track_row(
        ui,
        app,
        TrackRow {
            index,
            number: Some(index + 1),
            item: &item,
            context: &RowContext::Queue,
            show_cover: true,
            show_album: !compact,
            added_at: None,
            added_by: None,
            added_by_id: None,
            show_added_by: false,
            show_plays: false,
            compact,
            thin: false,
            shift,
            picked: false,
            picked_songs: &[],
            picked_positions: &[],
            position: None,
            occurrence: Some(occurrence),
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::Track;

    fn song(uri: &str) -> PlayableItem {
        PlayableItem::Track(Track {
            uri: uri.to_string(),
            ..Default::default()
        })
    }

    #[test]
    fn a_song_queued_twice_keeps_one_glide_key_per_copy() {
        let queue = [song("a"), song("b"), song("a")];
        assert_eq!(glide_key(&queue, 0).as_deref(), Some("a@0"));
        assert_eq!(glide_key(&queue, 1).as_deref(), Some("b@0"));
        // Counted from the top of the queue, not from the rows on screen.
        assert_eq!(glide_key(&queue, 2).as_deref(), Some("a@1"));
        assert_eq!(glide_key(&queue, 3), None);
    }
}
