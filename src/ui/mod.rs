//! Window layout: panels, overlays, keyboard shortcuts.

use std::sync::Arc;

pub mod artist;
pub mod collection;
pub(crate) mod devices;
mod dialogs;
pub(crate) mod friends;
pub(crate) mod held;
pub mod home;
mod keys;
pub mod library;
mod line;
pub mod login;
pub(crate) mod lyrics;
#[cfg(feature = "demo")]
pub use lyrics::enable_frame_hud;
pub mod new_releases;
pub mod palette;
pub mod player_bar;
mod prerelease;
pub mod queue;
pub mod radio;
mod rows_arrival;
pub mod search;
pub mod search_dropdown;
pub mod settings;
pub(crate) mod shape;
pub mod share;
pub mod show;
pub mod sidebar;
mod soloist;
mod swipe;
pub mod topbar;
mod update;
pub mod widgets;

use egui::{Align2, Color32, Context, CornerRadius, Frame, Id, Margin, Rect, Stroke, pos2, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::backend::AuthStatus;
use crate::model::{Action, Loadable, Page, ToastKind};
use crate::theme::{self, Icon};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let ctx = &ctx;
    keys::handle(app, ctx);
    swipe::handle(app, ctx);
    let signed_in = app.is_connected() && app.user.is_some();
    let connecting = matches!(app.auth, AuthStatus::Connecting | AuthStatus::Starting)
        || (app.is_connected() && app.user.is_none());
    if !signed_in {
        player_bar::end_tint_session(ctx);
        login::show(app, ui, connecting);
        keep_room_for_panels(app, ctx);
        update::show(app, ctx);
        toasts(app, ctx, 20.0);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }
    let soloist_view = app.soloist_view();
    if soloist_view != crate::app::SoloistView::App {
        player_bar::end_tint_session(ctx);
        if soloist_view == crate::app::SoloistView::Loading {
            login::show(app, ui, true);
        } else {
            soloist::onboarding(app, ui);
        }
        keep_room_for_panels(app, ctx);
        toasts(app, ctx, 20.0);
        caption_buttons(ui, &app.palette, app.locale);
        fastframe_titlebar::resize(ui);
        return;
    }
    if titlebar_spans_window(cfg!(target_os = "macos"), fastframe_titlebar::enabled()) {
        fastframe_titlebar::drag(
            ui,
            Rect::from_min_size(
                ui.max_rect().min,
                vec2(
                    ui.max_rect().width(),
                    header_drag_height(ui.ctx(), app.lyrics_fullscreen.is_none()),
                ),
            ),
        );
    }
    lyrics::cover_flight::begin(ctx, app.lyrics_fullscreen.is_some());
    // Full screen carries its own player dock; the bar would only repeat it.
    if app.lyrics_fullscreen.is_none() {
        player_bar::show(app, ui);
    }
    if app.lyrics_fullscreen.is_some() {
        lyrics::fullscreen(app, ui);
    } else {
        // Spotify's layout: the top bar spans the window, and the sidebar,
        // the page and the right panels all start under it.
        top_bar(app, ui);
        // The right panels slide in and out; one taking another's place
        // swaps at once instead, so the page never jumps twice. The sidebar
        // makes room for them, so this comes first.
        snap_right_panel_swaps(app, ui.ctx());
        if app.settings.sidebar_visible {
            sidebar::show(app, ui);
        }
        queue::sliding_side_panel(app, ui, app.show_queue_panel);
        friends::sliding_side_panel(app, ui, app.show_friends_panel);
        lyrics::now_playing_side_panel(app, ui, app.show_now_playing_panel);
        lyrics::collapsed_now_playing_strip(app, ui, now_playing_strip_shown(app));
        if app.show_lyrics_panel {
            lyrics::lyrics_page(app, ui);
        } else {
            central(app, ui);
        }
    }
    lyrics::fly_cover(app, ui);
    keep_room_for_panels(app, ctx);
    modals(app, ctx);
    update::show(app, ctx);
    widgets::drag_ghost(ctx, &app.palette, app.locale);
    toasts(app, ctx, theme::PLAYER_BAR_HEIGHT + 16.0);
    caption_buttons(ui, &app.palette, app.locale);
    fastframe_titlebar::resize(ui);
    remember_click_target(ctx);
}

// egui counts clicks by time and distance, even if a popup disappeared
// between them. Record the target after rows have handled this frame.
fn remember_click_target(ctx: &Context) {
    if !ctx.input(|input| input.pointer.any_click()) {
        return;
    }
    let target = if ctx.input(|input| input.pointer.primary_clicked()) {
        ctx.interaction_snapshot(|snapshot| snapshot.clicked)
            .or_else(|| {
                // A popup can disappear after a click on its padding. Remember
                // that layer, but leave gaps in the underlying song list untargeted.
                let pos = ctx.input(|input| input.pointer.interact_pos())?;
                ctx.layer_id_at(pos)
                    .filter(|layer| layer.order == egui::Order::Foreground)
                    .map(|layer| layer.id)
            })
    } else {
        None
    };
    ctx.data_mut(|data| data.insert_temp(Id::unique("last-click-target"), target));
}

fn double_click_changed_target(response: &egui::Response) -> bool {
    response.double_clicked()
        && response.ctx.data(|data| {
            data.get_temp::<Option<Id>>(Id::unique("last-click-target"))
                .flatten()
                .is_some_and(|previous| previous != response.id)
        })
}

/// The top bar across the whole window, above the sidebar, the page and the
/// right panels, on the window's own colour.
fn top_bar(app: &mut App, ui: &mut egui::Ui) {
    egui::Panel::top("topbar")
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(app.palette.window))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            topbar::show(app, ui);
        });
}

/// The id of the folded Now Playing panel's strip, which slides as the panels
/// do.
pub(crate) const NOW_PLAYING_STRIP: &str = "now-playing-strip";

/// The right panels' ids, with whether each is open.
fn right_panels(app: &App) -> [(&'static str, bool); 3] {
    [
        ("queue-panel", app.show_queue_panel),
        ("friends-panel", app.show_friends_panel),
        ("now-playing-panel", app.show_now_playing_panel),
    ]
}

fn panel_slide_id(id: &'static str) -> Id {
    Id::unique(("right-panel-slide", id))
}

/// How far the right panel `id` has slid towards `open`: 1 when fully out.
fn panel_slide(ctx: &Context, id: &'static str, open: bool) -> f32 {
    crate::motion::spring(ctx, panel_slide_id(id), open, crate::motion::Feel::Smooth)
}

/// Whether the right panel `id` is open and done sliding, so its drawn width
/// is its own.
pub(crate) fn panel_settled(ui: &egui::Ui, id: &'static str, open: bool) -> bool {
    open && panel_slide(ui.ctx(), id, open) >= 1.0
}

/// Shows the right panel `id`, `width` points wide, sliding in from the
/// window's edge as `open` turns on and back out as it turns off. On the way
/// it is laid out at its full width, so its text never reflows, and the part
/// past the edge is cut off; the page beside it is given the rest. `panel`
/// comes without its frame.
///
/// egui slides its panels the same way, but over a fixed time of its own.
pub(crate) fn sliding_panel<R>(
    ui: &mut egui::Ui,
    id: &'static str,
    open: bool,
    width: f32,
    panel: egui::Panel,
    frame: Frame,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<egui::InnerResponse<R>> {
    let slide = panel_slide(ui.ctx(), id, open);
    if slide >= 1.0 {
        // Only ever told that it is open, egui's own slide never starts.
        return panel.frame(frame).drag_to_open(false).show_collapsible(
            ui,
            &mut true,
            add_contents,
        );
    }
    let width = width.min(ui.available_width());
    let visible = (width * slide).round();
    if visible < 1.0 {
        // The ids after the panel are the same with it and without, as egui
        // keeps them for a closed panel.
        ui.skip_ahead_auto_ids(1);
        return None;
    }
    // The panel's left edge, and with it its contents', is where a strip of
    // the visible width has it. egui starts from the width it last drew.
    set_panel_width(ui, id, visible);
    let inner = (width - frame.total_margin().sum().x).max(0.0);
    let shown = panel
        // No handle on the way, or it would pass under the pointer.
        .resizable(false)
        .default_size(visible)
        .size_range(visible..=f32::INFINITY)
        .frame(frame)
        .show(ui, |ui| {
            ui.set_width(inner);
            add_contents(ui)
        });
    Some(shown)
}

/// When one right panel takes another's place, both jump to where they are
/// going: two panels sliding past each other would squeeze the page.
fn snap_right_panel_swaps(app: &App, ctx: &Context) {
    let open = right_panels(app)
        .into_iter()
        .find(|(_, open)| *open)
        .map(|(id, _)| id);
    let last_id = Id::unique("right-panel-open");
    let last = ctx.data(|data| data.get_temp::<Option<&'static str>>(last_id));
    if let Some(Some(before)) = last
        && open.is_some_and(|now| now != before)
    {
        for (id, open) in right_panels(app) {
            crate::motion::snap(ctx, panel_slide_id(id), open);
        }
    }
    ctx.data_mut(|data| data.insert_temp(last_id, open));
}

/// Whether the folded Now Playing strip holds the window's right edge.
fn now_playing_strip_shown(app: &App) -> bool {
    app.now_playing_collapsed
        && !app.show_now_playing_panel
        && !app.show_queue_panel
        && !app.show_friends_panel
        // The frame cache first: the common case, without cloning NowPlaying.
        && (app.frame_now().is_some() || app.now_playing().is_some())
}

/// How far the right panels have slid in, together: 1 with one fully out.
pub(crate) fn right_panels_slide(app: &App, ctx: &Context) -> f32 {
    right_panels(app)
        .into_iter()
        .map(|(id, open)| panel_slide(ctx, id, open))
        .sum::<f32>()
        .min(1.0)
}

/// How much of the page's right edge a panel or the folded strip has taken,
/// bringing its own gap. The strip leaves as a panel arrives, and the two
/// make up the whole edge all along.
fn right_side_taken(app: &App, ctx: &Context) -> f32 {
    let strip = panel_slide(ctx, NOW_PLAYING_STRIP, now_playing_strip_shown(app));
    (right_panels_slide(app, ctx) + strip).min(1.0)
}

/// The black between Spotify's cards: the sidebar, the page and the panel
/// beside it each sit on the window's colour with this much around them.
pub(crate) const CARD_GAP: f32 = 8.0;
/// The cards' corner radius: the sidebar, the page, the player bar and the
/// side panels. Continuous corners ([`shape`]) read a little tighter than a
/// circle of the same radius, so 10 here sits where Spotify's 8 px arcs do.
pub(crate) const CARD_RADIUS: f32 = 10.0;
/// Corners one level in, as Spotify layers its Now Playing panel: a card
/// inside a side panel (lyrics, Next up, the artist), drawn with the same
/// continuous corners as the panel, and artwork shown at the panel's width.
pub(crate) const INNER_CARD_RADIUS: f32 = 8.0;
/// The innermost corners: a small cover in a row, and the row's hover,
/// Spotify's 4 px.
pub(crate) const THUMB_RADIUS: f32 = 4.0;

/// The page's card: under the top bar, a gap from the sidebar and the
/// player bar, and from the window's edge unless a panel sits beside it. That
/// last gap goes as the panel slides in, so the page only ever moves one way.
pub(crate) fn page_card(app: &App, ctx: &Context, area: Rect, top: f32) -> Rect {
    let right = CARD_GAP * (1.0 - right_side_taken(app, ctx));
    Rect::from_min_max(
        pos2(area.left() + CARD_GAP, top),
        pos2(area.right() - right, area.bottom() - CARD_GAP),
    )
}

/// A side panel's card inside its `outer` rect: the gap on its left, top,
/// right and bottom.
pub(crate) fn side_card(outer: Rect) -> Rect {
    outer.shrink(CARD_GAP)
}

/// A side panel's frame: the window's colour, with the card's gap added to
/// `margin` all round.
pub(crate) fn side_panel_frame(window: Color32, margin: i8) -> Frame {
    Frame::new()
        .fill(window)
        .inner_margin(Margin::same(margin + CARD_GAP as i8))
}

/// Paints a side panel's card under what follows, inside a frame from
/// [`side_panel_frame`] with the same `margin`, and returns it.
pub(crate) fn side_panel_card(ui: &egui::Ui, fill: Color32, margin: i8) -> Rect {
    let outer = ui.max_rect().expand(f32::from(margin) + CARD_GAP);
    let card = side_card(outer);
    ui.painter().add(shape::filled(card, CARD_RADIUS, fill));
    card
}

/// Rounds `rect`'s corners by painting `around` over them, so whatever was
/// drawn inside, a Kawarp or a Canvas included, ends in a card. The corners
/// are continuous ones, like the cards' own ([`shape`]).
pub(crate) fn round_card_corners(painter: &egui::Painter, rect: Rect, around: Color32) {
    shape::mask_corners(painter, rect, CARD_RADIUS, around);
}

/// Everything drawn over the page, whichever view is under it: the device
/// picker, a dialog, and the Go to palette.
pub(crate) fn modals(app: &mut App, ctx: &Context) {
    lyrics::settings_window(app, ctx);
    devices::popup(app, ctx);
    // `dialogs::show` steps aside for the palette, which draws its own modal.
    dialogs::show(app, ctx);
    palette::show(app, ctx);
}

/// Where keyboard focus was around one of the app's own overlays.
#[derive(Clone, Copy, Default)]
struct ReturnFocus {
    open: bool,
    /// The control that had focus as the overlay opened, if one did: an
    /// overlay opened with the pointer leaves focus alone.
    opener: Option<egui::Id>,
    /// Passes left to move focus into the overlay, and back out of it.
    entering: u8,
    leaving: u8,
}

/// Moves keyboard focus into one of the app's own overlays as it opens from
/// the keyboard, and back to the control that opened it once it closes.
/// fastframe-ui's dialogs and menus and the Go to palette do their own.
///
/// Call it every pass, open or not, before the overlay draws.
pub(crate) fn return_focus(ctx: &Context, id: egui::Id, open: bool) {
    let key = id.with("return-focus");
    let mut state = ctx
        .data(|data| data.get_temp::<ReturnFocus>(key))
        .unwrap_or_default();
    let focused = ctx.memory(|memory| memory.focused());
    if open && !state.open {
        state.opener = focused;
        // More than one: a new area measures itself first and takes no focus.
        state.entering = if focused.is_some() { 3 } else { 0 };
        state.leaving = 0;
    } else if !open && state.open {
        state.entering = 0;
        // Twice: on the first pass without the overlay egui still holds the
        // page behind its modal layer.
        state.leaving = if state.opener.is_some() { 2 } else { 0 };
    }
    state.open = open;
    if state.entering > 0 {
        if focused.is_none() || focused == state.opener {
            state.entering -= 1;
            ctx.memory_mut(|memory| {
                if let Some(focused) = memory.focused() {
                    memory.surrender_focus(focused);
                }
                memory.move_focus(egui::FocusDirection::Next);
            });
            ctx.request_repaint();
        } else {
            state.entering = 0;
        }
    }
    if state.leaving > 0 {
        state.leaving -= 1;
        if let Some(opener) = state.opener.filter(|id| ctx.read_response(*id).is_some()) {
            ctx.memory_mut(|memory| memory.request_focus(opener));
            ctx.request_repaint();
        }
    }
    ctx.data_mut(|data| data.insert_temp(key, state));
}

/// Prefer room for the panels and page without demanding a window wider
/// than its monitor. Keep the base minimum on very small screens.
fn main_min_width(page: f32, sidebar: f32, right_panel: bool, monitor: Option<f32>) -> f32 {
    let right = if right_panel {
        theme::SIDE_PANEL_MIN_WIDTH
    } else {
        0.0
    };
    let desired = sidebar + right + page;
    // Keep room for the native window frame on a portrait display, even
    // when open panels would prefer more width than the screen can hold.
    let available = monitor
        .filter(|width| width.is_finite() && *width > 0.0)
        .map_or(f32::INFINITY, |width| (width - 16.0).floor());
    desired.min(available).max(crate::window::MAIN_MIN_SIZE[0])
}

/// The sidebar's narrowest width.
pub(crate) const SIDEBAR_MIN_WIDTH: f32 = 160.0;

/// Raise the window's minimum width while a right panel is open, so even at
/// its narrowest the page or Lyrics view beside the panel keeps the room its
/// top bar needs (#624), and lower it again once it closes. Window managers
/// that tile ignore the minimum; the panels still give way there.
/// The monitor's width caps this request so portrait displays can hold it.
///
/// Full-screen lyrics draw no sidebar or side panel (an open queue becomes a
/// column inside them), so they ask for no room for them. A screen narrower
/// than the panels' minimum, such as a portrait monitor, then holds the
/// full-screen window without a minimum wider than itself (#783).
fn keep_room_for_panels(app: &App, ctx: &Context) {
    if crate::window::fixed_size() {
        return;
    }
    let panels = app.lyrics_fullscreen.is_none()
        && app.is_connected()
        && app.user.is_some()
        && app.soloist_view() == crate::app::SoloistView::App;
    let sidebar = if panels && app.settings.sidebar_visible {
        if app.settings.sidebar_rail {
            sidebar::RAIL_MIN_WIDTH
        } else {
            SIDEBAR_MIN_WIDTH
        }
    } else {
        0.0
    };
    let width = main_min_width(
        topbar::least_width(ctx),
        sidebar,
        panels && (app.show_queue_panel || app.show_friends_panel || app.show_now_playing_panel),
        ctx.input(|input| input.viewport().monitor_size.map(|size| size.x)),
    )
    .round();
    let id = Id::unique("main-min-width");
    let target = (width, ctx.pixels_per_point());
    // The backend stores a physical minimum. Apply it on startup and again
    // after a DPI or zoom change, even when the logical width stays the same.
    if ctx.data(|data| data.get_temp::<(f32, f32)>(id)) != Some(target) {
        ctx.data_mut(|data| data.insert_temp(id, target));
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(vec2(
            width,
            crate::window::MAIN_MIN_SIZE[1],
        )));
    }
}

/// How a resizable side panel fits beside the page.
pub(crate) struct PanelFit {
    /// The widths the panel may take this frame.
    pub range: std::ops::RangeInclusive<f32>,
    /// The chosen width within them.
    pub width: f32,
    /// Whether the room the page needs holds the panel under the width the
    /// person chose for it.
    pub yielding: bool,
}

/// Fit a side panel between `range` and the page beside it. The panel gives
/// up width, down to its minimum, so the page keeps `room_for_page`, the
/// least its top bar needs (#624). The width chosen for the panel stays in
/// the settings and comes back once the window widens again.
///
/// `room` is what the panel and everything after it share. `ui` is the one
/// the panel is shown in: since egui 0.37 a panel's id comes from its parent
/// `Ui` and its salt.
pub(crate) fn yielding_panel(
    ui: &egui::Ui,
    id: &str,
    range: std::ops::RangeInclusive<f32>,
    chosen: f32,
    room: f32,
) -> PanelFit {
    let (min, max) = range.into_inner();
    let max = max.min(room).max(min);
    let width = chosen.clamp(min, max);
    // egui remembers the width the panel last drew at. While nobody drags
    // its handle, hand it back the chosen width, either way: a resize made
    // elsewhere (the fullscreen queue column shares the queue width) shows
    // here too, and the panel never writes a stale width back over it.
    if !panel_dragged(ui, id) {
        set_panel_width(ui, id, width);
    }
    PanelFit {
        range: min..=max,
        width,
        yielding: max < chosen - 0.5,
    }
}

/// Has egui start the panel `id`, shown in `ui`, from `width`, if it has drawn
/// it before.
fn set_panel_width(ui: &egui::Ui, id: &str, width: f32) {
    let ctx = ui.ctx();
    let id = ui.make_persistent_id(id);
    if let Some(mut state) = egui::containers::panel::PanelState::load(ctx, id)
        && (state.outer_rect.width() - width).abs() > 0.5
    {
        state.outer_rect.set_width(width);
        ctx.data_mut(|data| data.insert_persisted(id, state));
    }
}

/// Whether the person is dragging the resize handle of the panel `id`
/// shown in `ui` right now.
pub(crate) fn panel_dragged(ui: &egui::Ui, id: &str) -> bool {
    ui.ctx()
        .is_being_dragged(ui.make_persistent_id(id).with("__resize"))
}

/// Whether a panel's new width is one the person chose: it moved while not
/// held back by the page, or by their own drag.
pub(crate) fn panel_width_chosen(ui: &egui::Ui, id: &str, fit: &PanelFit) -> bool {
    !fit.yielding || panel_dragged(ui, id)
}

/// The id of the panel `id` shown in the root `Ui`, as the app shows its
/// side panels and player bar.
#[cfg(test)]
pub(crate) fn root_panel_id(id: &str) -> Id {
    egui::ViewportId::ROOT.root_ui_id().with(id)
}

/// Keeps the most recent loading preview of each metadata type available to
/// the loaded hero as an artwork fallback. The fixed typed slot bounds this to
/// one playlist, album, artist, and show instead of scanning known metadata on
/// every loaded frame.
fn loading_preview<T>(
    ctx: &Context,
    key: &str,
    details: &Loadable<T>,
    known: impl FnOnce() -> Option<T>,
) -> Option<Arc<T>>
where
    T: Send + Sync + 'static,
{
    let memory_id = Id::unique("collection-loading-preview");
    let key = Id::unique(key);
    if details.get().is_some() {
        ctx.data(|data| data.get_temp::<(Id, Arc<T>)>(memory_id))
            .filter(|(stored_key, _)| *stored_key == key)
            .map(|(_, preview)| preview)
    } else {
        let preview = known().map(Arc::new);
        ctx.data_mut(|data| match &preview {
            Some(preview) => {
                data.insert_temp(memory_id, (key, Arc::clone(preview)));
            }
            None => data.remove::<(Id, Arc<T>)>(memory_id),
        });
        preview
    }
}

fn page_tint(app: &mut App) -> Option<Color32> {
    // Borrowed: every read below shares the app, nothing mutates it here.
    let page = app.page();
    let image = match page {
        Page::Playlist(id) => app
            .playlist_pages
            .get(id)
            .and_then(|page| page.playlist.get())
            .or_else(|| app.known_playlist(id))
            .and_then(|playlist| pick_image(&playlist.images, 64))
            .map(str::to_string),
        Page::Album(id) => app
            .album_pages
            .get(id)
            .and_then(|page| page.album.get())
            .or_else(|| app.known_album(id))
            .and_then(|album| pick_image(&album.images, 64))
            .map(str::to_string),
        Page::Artist(id) | Page::ArtistLikedSongs(id) => app
            .artist_pages
            .get(id)
            .and_then(|page| page.artist.get())
            .or_else(|| app.known_artist(id))
            .and_then(|artist| pick_image(&artist.images, 64))
            .map(str::to_string),
        Page::Show(id) => app
            .show_pages
            .get(id)
            .and_then(|page| page.show.get())
            .or_else(|| app.known_show(id))
            .and_then(|show| pick_image(&show.images, 64))
            .map(str::to_string),
        Page::Radio(seed) => pick_image(&app.radio_images(seed), 64).map(str::to_string),
        Page::LikedSongs => {
            return app
                .settings
                .accent_from_art
                .then_some(Color32::from_rgb(0x50, 0x38, 0xc8));
        }
        _ => None,
    };
    if !app.settings.accent_from_art && image.is_some() {
        return None;
    }
    match image {
        Some(url) => app.tint_for(Some(&url)).or_else(|| app.now_playing_tint()),
        None => app.now_playing_tint(),
    }
}

fn central(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let tint = page_tint(app);
    egui::CentralPanel::default()
        .frame(Frame::new().fill(palette.window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let page = app.page().clone();
            let overview = matches!(
                page,
                Page::Home | Page::Search | Page::Settings | Page::Queue
            );
            // The wash belongs to the page's hero, so it scrolls away with
            // it. The page's offset is known once it has been laid out, so
            // the previous frame's serves.
            let scrolled_id = Id::unique(("page-scrolled", page.encode()));
            let scrolled = ui
                .ctx()
                .data(|data| data.get_temp::<f32>(scrolled_id))
                .unwrap_or(0.0);
            let countdown = matches!(&page, Page::Album(id)
                if app.album_pages.get(id).is_some_and(|page| page.prerelease.is_some()));
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            // egui fades a scrolled page's edge into the panel's plain
            // colour, which shows as a pale band over a cover's tint; the
            // page casts a shadow under the header instead.
            ui.spacing_mut().scroll.fade.strength = 0.0;
            // Spotify's layout: the page a rounded card under the top bar,
            // apart from the sidebar, the panel beside it and the player bar.
            let card = page_card(app, ui.ctx(), rect, ui.cursor().top() + CARD_GAP);
            if card.height() < 40.0 || card.width() < 40.0 {
                return;
            }
            ui.painter()
                .add(shape::filled(card, CARD_RADIUS, palette.panel));
            swipe::page(ui, card);
            // Countdown pages own their hero gradient. The generic artwork wash
            // otherwise leaves an unrelated color band behind the search bar.
            let wash = (!countdown)
                .then(|| header_wash(&palette, overview, tint))
                .flatten();
            if let Some((top, bottom)) = eased_wash(ui.ctx(), wash) {
                let mut washed = ui.new_child(egui::UiBuilder::new().max_rect(card));
                washed.set_clip_rect(card.intersect(ui.clip_rect()));
                widgets::paint_vertical_gradient(&washed, header_rect(card, scrolled), top, bottom);
            }
            let mut inside = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(card)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            inside.set_clip_rect(card.intersect(ui.clip_rect()));
            let ui = &mut inside;
            // One banner at a time: a song that will not play matters more
            // than a slow app, which waits its turn.
            if app.dialog.is_none() && page != Page::Settings {
                if app.soloist_waiting() {
                    soloist::banner(app, ui);
                } else if app.audio_key_banner {
                    audio_key_banner(app, ui);
                } else if app.quota_banner {
                    quota_banner(app, ui);
                } else if app.slow_banner {
                    slow_banner(app, ui);
                }
            }
            let page_key = page.encode();
            let drawn = page.clone();
            // The next page rises into the card as its contents fade in.
            let arrival = lyrics::Arrival::at(ui, page_arrival(ui.ctx(), &page_key));
            let opacity = ui.opacity();
            // It starts part way: from nothing, a change of page blinks.
            ui.set_opacity(opacity * egui::lerp(0.35..=1.0, arrival.shown()));
            let mut area = egui::ScrollArea::vertical().auto_shrink([false, false]);
            if let Some((_, offset)) = app.restore_scroll.take().filter(|(at, _)| *at == page_key) {
                area = area.vertical_scroll_offset(offset);
            }
            let scroll = crate::autoscroll::show(
                ui,
                ("page", &page_key),
                area,
                egui::Vec2b::new(false, true),
                |ui| {
                    Frame::new()
                        .inner_margin(Margin {
                            left: widgets::PAGE_PADDING as i8,
                            right: widgets::PAGE_PADDING as i8,
                            top: 4,
                            bottom: 48,
                        })
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            match page {
                                Page::Home => home::show(app, ui),
                                Page::TopSongs => collection::top_songs(app, ui),
                                Page::NewReleases => new_releases::page(app, ui),
                                Page::Search => search::show(app, ui),
                                Page::LikedSongs => collection::liked(app, ui),
                                Page::Albums | Page::Artists | Page::Podcasts | Page::Episodes => {
                                    library::show(app, ui, page)
                                }
                                Page::Playlist(id) => collection::playlist(app, ui, &id),
                                Page::Album(id) => collection::album(app, ui, &id),
                                Page::Artist(id) => artist::show(app, ui, &id),
                                Page::ArtistLikedSongs(id) => artist::liked_songs(app, ui, &id),
                                Page::Show(id) => show::show(app, ui, &id),
                                Page::Radio(seed) => radio::radio(app, ui, &seed),
                                Page::Queue => queue::page(app, ui),
                                Page::Settings => settings::show(app, ui),
                            }
                        });
                    if app.dialog.is_none() && !app.show_devices {
                        keys::scroll_page(ui);
                    }
                },
            );
            arrival.end(ui);
            ui.set_opacity(opacity);
            rows_arrival::page_drawn(ui.ctx(), &drawn);
            app.page_scroll = Some((page_key, scroll.state.clamped_offset().y));
            ui.ctx()
                .data_mut(|data| data.insert_temp(scrolled_id, scroll.state.clamped_offset().y));
            header_shadow(
                ui,
                scroll.inner_rect,
                scroll.state.clamped_offset().y,
                palette.dark,
            );
            round_card_corners(&ui.painter().with_clip_rect(card), card, palette.window);
            swipe::arrow(app, ui, card);
        });
}

/// How far the page `key` has arrived, 0 to 1: a change of page starts over,
/// and the first page of a run is simply there.
fn page_arrival(ctx: &Context, key: &str) -> f32 {
    use crate::motion::{Feel, restart, spring};
    let id = Id::unique("page-arrival");
    let before = ctx.data(|data| data.get_temp::<Arc<str>>(id));
    if before.as_deref() != Some(key) {
        ctx.data_mut(|data| data.insert_temp::<Arc<str>>(id, key.into()));
        if before.is_some() {
            restart(ctx, id, Feel::Gentle);
        }
    }
    spring(ctx, id, true, Feel::Gentle)
}

/// Where the "Why?" link of the slow-app banner leads.
const SLOW_BANNER_GUIDE: &str = "https://rustispot.ssoggy.com/troubleshooting/#rate-limits";
/// Where the "Why?" link of the audio-key banner leads.
pub const AUDIO_KEY_GUIDE: &str = "https://rustispot.ssoggy.com/troubleshooting/#audio-key";

/// A strip under the top bar suggesting a personal app, after Spotify
/// told the shared app, which only listeners signed in before 0.14.2 still
/// use, that it sent too many requests. It stays put while the
/// page scrolls, and goes when it is closed.
fn slow_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(locale, "Spotify is being slow on the shared sign-in."),
        &gettext(
            locale,
            "RustiSpot no longer offers the shared sign-in, and Spotify can stop accepting it at any time. Register RustiSpot and you won't have to wait.",
        ),
        false,
        vec![
            (
                gettext(locale, "Register RustiSpot"),
                Action::OpenPersonalAppSetup,
            ),
            (
                // Translators: a button that opens a page explaining why
                // the banner it sits in appeared.
                gettext(locale, "Why?"),
                Action::OpenUrl(SLOW_BANNER_GUIDE.into()),
            ),
        ],
        Some(Action::CloseSlowBanner),
    );
}

/// A strip under the top bar after Spotify refused the key that decrypts a
/// song on this computer, offering another Spotify device, which fetches
/// its own audio, and the guide's explanation.
fn audio_key_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &gettext(
            locale,
            "Spotify won't let this computer play this song right now.",
        ),
        &gettext(
            locale,
            "Spotify refused the key that unlocks the audio. RustiSpot can't fix that, but it sometimes clears up on its own. You can still play on your phone or another Spotify device.",
        ),
        false,
        vec![
            (
                gettext(locale, "Play on another device"),
                Action::PlayOnAnotherDevice,
            ),
            (
                gettext(locale, "Why?"),
                Action::OpenUrl(AUDIO_KEY_GUIDE.into()),
            ),
        ],
        Some(Action::CloseAudioKeyBanner),
    );
}

/// A strip under the top bar while Spotify has paused requests for a
/// used-up allowance, saying what still works, with the guide.
fn quota_banner(app: &mut App, ui: &mut egui::Ui) {
    use crate::i18n::gettext;
    let locale = app.locale;
    banner(
        app,
        ui,
        &widgets::quota_headline(locale),
        &widgets::quota_detail(locale),
        false,
        vec![(
            gettext(locale, "Why?"),
            Action::OpenUrl(widgets::QUOTA_GUIDE.into()),
        )],
        Some(Action::CloseQuotaBanner),
    );
}

/// A notice under the top bar: a bold line, with a spinner while `busy`, a
/// sentence or two, its buttons with the main one first, and a close button
/// unless the notice goes by itself.
fn banner(
    app: &mut App,
    ui: &mut egui::Ui,
    title: &str,
    text: &str,
    busy: bool,
    buttons: Vec<(std::borrow::Cow<'static, str>, Action)>,
    close: Option<Action>,
) {
    use crate::i18n::gettext;
    let palette = app.palette;
    let locale = app.locale;
    Frame::new()
        .outer_margin(Margin {
            left: widgets::PAGE_PADDING as i8,
            right: widgets::PAGE_PADDING as i8,
            top: 0,
            bottom: 8,
        })
        .fill(palette.surface)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(Margin {
            left: 16,
            right: 6,
            top: 12,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if let Some(close) = close
                    && theme::icon_button(
                        ui,
                        Icon::X,
                        16.0,
                        palette.secondary,
                        palette.text,
                        &gettext(locale, "Close banner"),
                    )
                    .clicked()
                {
                    app.actions.push(close);
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                    ui.horizontal(|ui| {
                        if busy {
                            theme::spinner(ui, 14.0, palette.accent);
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(title)
                                    .font(theme::bold(14.0))
                                    .color(palette.text),
                            )
                            .wrap(),
                        );
                    });
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(theme::regular(13.0))
                                .color(palette.secondary),
                        )
                        .wrap(),
                    );
                    if !buttons.is_empty() {
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (index, (label, action)) in buttons.into_iter().enumerate() {
                                if theme::pill_button(ui, &palette, &label, index == 0).clicked() {
                                    app.actions.push(action);
                                }
                            }
                        });
                    }
                });
            });
        });
}

/// The gradient behind a page's header, top to bottom: the art's colour
/// blended into the window, stronger on a cover's own page than on an
/// overview, or else the palette's `tint` fading out, whose alpha is its
/// strength. `None` leaves the plain window.
fn header_wash(
    palette: &theme::Palette,
    overview: bool,
    art: Option<Color32>,
) -> Option<(Color32, Color32)> {
    if let Some(art) = art {
        let strength = if overview { 0.45 } else { 0.85 };
        // The page is a card on the panel's colour; the wash fades into it.
        return Some((blend(palette.panel, art, strength), palette.panel));
    }
    (palette.tint.a() > 0).then_some((palette.tint, Color32::TRANSPARENT))
}

/// The header's wash, eased: a page whose cover colour arrives after the
/// page, or a move to another page, fades the wash over instead of
/// flashing it.
fn eased_wash(ctx: &Context, wash: Option<(Color32, Color32)>) -> Option<(Color32, Color32)> {
    let (top, bottom) = wash.unwrap_or((Color32::TRANSPARENT, Color32::TRANSPARENT));
    let seconds = crate::motion::seconds(ctx, 0.35);
    let ease = |part: &'static str, colour: Color32| {
        let channel = |axis: usize| {
            ctx.animate_value_with_time(
                Id::unique(("page-wash", part, axis)),
                f32::from(colour.to_array()[axis]),
                seconds,
            )
            .round() as u8
        };
        Color32::from_rgba_premultiplied(channel(0), channel(1), channel(2), channel(3))
    };
    let (top, bottom) = (ease("top", top), ease("bottom", bottom));
    (top.a() > 0 || bottom.a() > 0).then_some((top, bottom))
}

/// Where the header's wash is painted: the top of the panel, moved up by
/// how far the page has scrolled, so it leaves with the hero.
fn header_rect(panel: Rect, scrolled: f32) -> Rect {
    Rect::from_min_size(
        panel.min - vec2(0.0, scrolled.max(0.0)),
        vec2(panel.width(), 340.0),
    )
}

/// The shadow the header casts on a page scrolled under it, deepening over
/// the first few points of scrolling. Dark in both themes, lighter over a
/// light page.
fn header_shadow(ui: &egui::Ui, page: Rect, scrolled: f32, dark: bool) {
    let depth = (scrolled / 24.0).clamp(0.0, 1.0);
    if depth <= 0.0 {
        return;
    }
    let strength = if dark { 110.0 } else { 36.0 };
    let rect = Rect::from_min_size(page.min, vec2(page.width(), 14.0));
    widgets::paint_vertical_gradient(
        ui,
        rect,
        egui::Color32::from_black_alpha((strength * depth) as u8),
        egui::Color32::TRANSPARENT,
    );
}

/// What the top of the main window shows, for where the macOS traffic
/// lights sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowTop {
    /// A page that draws edge to edge (full screen lyrics): the
    /// lights stay in AppKit's own 28-point strip, which the page leaves
    /// free with [`theme::titlebar_inset`].
    Edge,
    /// The top bar, or the login and setup pages' header of the same
    /// height: the lights share the bar's centre line, as in Spotify.
    Header,
}

/// AppKit's own title bar strip, in AppKit points.
const NATIVE_TITLEBAR: f32 = 28.0;

/// The height, in egui points, of the row the traffic lights centre in, and
/// the bar scales with egui's zoom; the
/// native strip does not, so it is divided by `zoom`.
fn traffic_light_row_for(top: WindowTop, zoom: f32) -> f32 {
    match top {
        WindowTop::Edge => NATIVE_TITLEBAR / zoom,
        WindowTop::Header => theme::top_bar_height(),
    }
}

/// Where this frame wants the macOS traffic lights: the height of the row
/// they centre in, for `fastframe_titlebar::align_traffic_lights`, which
/// does nothing off macOS and in full screen. `None` leaves them alone.
pub fn traffic_light_row(app: &App, ctx: &egui::Context) -> Option<f32> {
    let top = if app.lyrics_fullscreen.is_some() {
        WindowTop::Edge
    } else {
        WindowTop::Header
    };
    Some(traffic_light_row_for(top, ctx.zoom_factor()))
}

/// The macOS header's height above the page: the top bar alone, since the
/// traffic lights sit in its row ([`traffic_light_row`]); the bar under
/// AppKit's strip where a page leaves the lights in that strip.
fn header_drag_height(ctx: &egui::Context, lights_in_bar: bool) -> f32 {
    if lights_in_bar {
        theme::top_bar_height()
    } else {
        theme::top_bar_height() + theme::titlebar_inset(ctx)
    }
}

/// Without a native title bar, the top of every panel drags the window, not
/// only the page's top bar.
const fn titlebar_spans_window(on_macos: bool, custom_titlebar: bool) -> bool {
    on_macos || custom_titlebar
}

/// The room the top bar's own controls need beside the caption buttons: the
/// 760-point minimum with the default 250-point sidebar leaves 510 points.
const TOPBAR_MIN_CONTENT: f32 = 510.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WindowControlsReservation {
    pub topbar_width: f32,
    pub topbar_top: f32,
    pub queue_top: f32,
    pub now_playing_top: f32,
}

/// The caption buttons on the right belong to the outermost header: the
/// queue's or the Now Playing view's when one of those panels is open,
/// otherwise the top bar, beside its controls or above them when the page
/// is too narrow.
fn controls_reservation(
    footprint: fastframe_titlebar::Footprint,
    queue: bool,
    now_playing: bool,
    topbar_width: f32,
) -> WindowControlsReservation {
    let mut space = WindowControlsReservation {
        topbar_width: 0.0,
        topbar_top: 0.0,
        queue_top: 0.0,
        now_playing_top: 0.0,
    };
    if footprint.right <= 0.0 {
        return space;
    }
    // The top bar spans the window over the side panels, so the buttons
    // are always beside its controls.
    let _ = (queue, now_playing);
    let reserve = footprint.reserve(topbar_width, TOPBAR_MIN_CONTENT);
    space.topbar_width = reserve.inline_width;
    space.topbar_top = reserve.push_down;
    space
}

/// Left-hand Linux controls sit above the sidebar's navigation rows.
pub(super) fn linux_left_controls_inset(ctx: &egui::Context) -> f32 {
    if !cfg!(target_os = "linux") {
        return 0.0;
    }
    let footprint = fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT);
    if footprint.left > 0.0 {
        footprint.height
    } else {
        0.0
    }
}

pub(super) fn window_controls_reservation(
    ctx: &egui::Context,
    queue: bool,
    now_playing: bool,
    topbar_width: f32,
) -> WindowControlsReservation {
    controls_reservation(
        fastframe_titlebar::footprint(ctx, theme::CUSTOM_TOP_BAR_HEIGHT),
        queue,
        now_playing,
        topbar_width,
    )
}

/// Draws the caption buttons over the window's top corners in the palette's
/// colours: Windows' glyphs in the secondary text colour, GNOME's round
/// buttons in the text colour on the hover surface.
fn caption_buttons(ui: &mut egui::Ui, palette: &theme::Palette, locale: crate::i18n::Locale) {
    use crate::i18n::gettext;
    let style = fastframe_titlebar::Style {
        icon: if cfg!(target_os = "linux") {
            palette.text
        } else {
            palette.secondary
        },
        button: palette.surface_hover,
        header_height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };
    // Literal calls, so xgettext extracts each label.
    let minimize = gettext(locale, "Minimize");
    let maximize = gettext(locale, "Maximize");
    let restore = gettext(locale, "Restore");
    let close = gettext(locale, "Close");
    let labels = fastframe_titlebar::Labels {
        minimize: &minimize,
        maximize: &maximize,
        restore: &restore,
        close: &close,
    };
    fastframe_titlebar::controls(ui, &style, &labels);
}

pub fn blend(base: Color32, tint: Color32, amount: f32) -> Color32 {
    let a = egui::Rgba::from(base);
    let b = egui::Rgba::from(tint);
    let mixed = a * (1.0 - amount) + b * amount;
    let mut color = Color32::from(mixed);
    color[3] = 255;
    color
}

/// How long a toast takes to fade in, and to fade out at the end of its
/// life.
const TOAST_FADE_IN: f32 = 0.15;
const TOAST_FADE_OUT: f32 = 0.4;
/// How long a toast takes to rise into place.
const TOAST_ARRIVAL: f32 = 0.25;

/// When the toasts of these ages, each with its lifetime, next need a frame: at once while one
/// fades, otherwise when the next starts to fade out or, `unfaded`, leaves.
/// `None` with no toasts.
pub(crate) fn toast_wake(ages: impl Iterator<Item = (f32, f32)>) -> Option<std::time::Duration> {
    ages.map(|(age, life)| {
        let fades_out = life - TOAST_FADE_OUT;
        let wait = if age < TOAST_ARRIVAL || age >= fades_out {
            0.0
        } else {
            fades_out - age
        };
        std::time::Duration::from_secs_f32(wait.max(0.0))
    })
    .min()
}

/// One toast: a badge saying how it went, what happened, and under it why.
/// Returns where it is, and the room kept in it for its button.
fn toast_card(
    ui: &mut egui::Ui,
    toast: &crate::model::Toast,
    palette: &theme::Palette,
    offline: bool,
) -> (Rect, Option<Rect>) {
    let button = toast
        .action
        .as_ref()
        .map(|action| vec2(theme::soft_button_width(ui, &action.label), TOAST_BUTTON));
    let card = Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(TOAST_RADIUS))
        .inner_margin(Margin::symmetric(14, 12))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 28,
            spread: 0,
            color: palette.shadow,
        })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 2.0);
            // Laid out at its own width. The area remembers its
            // size, so after a short toast a label left to wrap
            // at the area's width broke long messages on every
            // word.
            let wrap = if button.is_some() { 240.0 } else { 290.0 };
            let lay =
                |text: &str, font, color| ui.painter().layout(text.to_owned(), font, color, wrap);
            let title = if toast.detail.is_some() {
                lay(&toast.message, theme::semibold(13.5), palette.text)
            } else {
                lay(&toast.message, theme::medium(13.5), palette.text)
            };
            let detail = toast
                .detail
                .as_deref()
                .map(|text| lay(text, theme::regular(12.5), palette.secondary));
            // Centred on one line, and beside the first of more.
            let one_line = detail.is_none() && title.rows.len() == 1;
            let row = |ui: &mut egui::Ui| {
                let (icon, color) = match toast.kind {
                    ToastKind::Info => (Icon::CircleCheck, palette.accent),
                    ToastKind::Error if offline => (Icon::WifiOff, palette.warning),
                    ToastKind::Error => (Icon::CircleAlert, palette.danger),
                };
                let (badge, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(28.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(badge.center(), 14.0, color.gamma_multiply(0.16));
                theme::paint_icon(ui, icon, badge, 16.0, color);
                let room = |ui: &mut egui::Ui| {
                    button.map(|size| ui.allocate_exact_size(size, egui::Sense::hover()).0)
                };
                // The button ends a single line, and goes under more.
                if one_line {
                    announce(ui, title);
                    return room(ui);
                }
                ui.vertical(|ui| {
                    announce(ui, title);
                    if let Some(detail) = detail {
                        announce(ui, detail);
                    }
                    if button.is_some() {
                        ui.add_space(6.0);
                    }
                    room(ui)
                })
                .inner
            };
            if one_line {
                ui.horizontal(row).inner
            } else {
                ui.horizontal_top(row).inner
            }
        });
    (card.response.rect, card.inner)
}

/// A line of a toast, which a screen reader reads out as it appears: nothing
/// else moves focus to it.
fn announce(ui: &mut egui::Ui, text: std::sync::Arc<egui::Galley>) {
    let line = ui.add(egui::Label::new(text));
    ui.ctx()
        .accesskit_node_builder(line.id, |node| node.set_live(egui::accesskit::Live::Polite));
}

pub(crate) fn toasts(app: &mut App, ctx: &egui::Context, bottom_offset: f32) {
    if app.toasts.is_empty() {
        return;
    }
    let palette = app.palette;
    let placed = egui::Area::new(egui::Id::unique("toasts"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-TOAST_EDGE, -bottom_offset))
        .order(egui::Order::Tooltip)
        .interactable(false)
        // Each toast fades itself in; the area's own fade would ask for
        // frames at the display's rate on top.
        .fade_in(false)
        .show(ctx, |ui| {
            let gap = 8.0;
            ui.spacing_mut().item_spacing.y = gap;
            let layer = ui.layer_id();
            let end = |ctx: &egui::Context| {
                ctx.graphics(|graphics| {
                    graphics
                        .get(layer)
                        .map_or(egui::layers::ShapeIdx(0), egui::layers::PaintList::next_idx)
                })
            };
            let mut drawn = Vec::with_capacity(app.toasts.len());
            let mut buttons = Vec::with_capacity(app.toasts.len());
            for toast in &app.toasts {
                let (alpha, arrived) = toast_motion(
                    toast.created.elapsed().as_secs_f32(),
                    toast.lifetime().as_secs_f32(),
                );
                let start = end(ui.ctx());
                let top = ui.cursor().top();
                ui.set_opacity(alpha);
                let (card, button) = toast_card(ui, toast, &palette, app.offline);
                let height = ui.min_rect().bottom() - top;
                drawn.push((start, end(ui.ctx()), height, card, arrived));
                buttons.push(button.map(|button| (button, alpha)));
            }
            // The area was placed for the stack it held last frame, so a
            // toast that has just come or gone leaves its foot out of place.
            let foot = ctx.content_rect().bottom() - bottom_offset;
            let settle = foot - ui.min_rect().bottom();
            let settle = if settle.abs() < 1.0 { 0.0 } else { settle };
            // Each comes up from under the stack, and the ones above it make
            // room as it does rather than jump by its height.
            let reduced = app.motion.reduced();
            let mut below = 0.0;
            let mut placed = Vec::new();
            let drawn = app.toasts.iter().zip(drawn).zip(buttons);
            for ((toast, (start, end, height, card, arrived)), button) in drawn.rev() {
                let left = if reduced { 0.0 } else { 1.0 - arrived };
                let shift = settle + below + TOAST_RISE * left;
                below += (height + gap) * left;
                // Short and long ones share the right edge they hang from.
                let across = ctx.content_rect().right() - TOAST_EDGE - card.right();
                if let Some((button, alpha)) = button {
                    let by = vec2(across, shift);
                    placed.push((toast.id, card.translate(by), button.translate(by), alpha));
                }
                if shift != 0.0 || across != 0.0 {
                    let down = egui::emath::TSTransform::from_translation(vec2(across, shift));
                    ctx.graphics_mut(|graphics| {
                        graphics.entry(layer).transform_range(start, end, down);
                    });
                }
            }
            placed
        })
        .inner;
    toast_buttons(app, ctx, &palette, placed);
}

/// The buttons of the toasts that have one, over the cards: each toast's id,
/// its card, where its button goes and how opaque it is. They are areas of
/// their own, so a click anywhere else on a toast reaches what is under it.
fn toast_buttons(
    app: &mut App,
    ctx: &egui::Context,
    palette: &theme::Palette,
    placed: Vec<(u64, Rect, Rect, f32)>,
) {
    let pointer = ctx.pointer_hover_pos();
    for (id, card, place, alpha) in placed {
        let Some(toast) = app.toasts.iter_mut().find(|toast| toast.id == id) else {
            continue;
        };
        let Some(action) = &toast.action else {
            continue;
        };
        let button = egui::Area::new(egui::Id::unique("toast-button").with(id))
            .fixed_pos(place.min)
            .order(egui::Order::Tooltip)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                theme::soft_button(ui, palette, None, &action.label, false)
            })
            .inner;
        if button.has_focus() || pointer.is_some_and(|at| card.contains(at)) {
            toast.hold();
        }
        if button.clicked() {
            app.actions.push(Action::UseToast(id));
        }
    }
}

/// Quick away and slow to settle, for things that come in.
pub(crate) const EASE_OUT: lyrics::motion::Bezier = lyrics::motion::Bezier(0.23, 1.0, 0.32, 1.0);

/// How far under its place a toast starts.
const TOAST_RISE: f32 = 12.0;
const TOAST_RADIUS: u8 = 14;
/// The height of a toast's button, which is [`theme::soft_button`]'s.
const TOAST_BUTTON: f32 = 30.0;
/// The room between the toasts and the window's right edge.
const TOAST_EDGE: f32 = 20.0;

/// A toast's opacity and how far it has come into place, `age` seconds into
/// its `life`.
fn toast_motion(age: f32, life: f32) -> (f32, f32) {
    let alpha = (age / TOAST_FADE_IN)
        .min((life - age) / TOAST_FADE_OUT)
        .clamp(0.0, 1.0);
    (alpha, EASE_OUT.ease(age / TOAST_ARRIVAL))
}

#[cfg(test)]
mod toast_tests {
    use super::*;

    #[test]
    fn a_toast_arrives_stays_and_fades() {
        assert_eq!(toast_motion(0.0, 3.2), (0.0, 0.0));
        let (alpha, arrived) = toast_motion(0.1, 3.2);
        assert!(alpha > 0.0 && alpha < 1.0 && arrived > 0.5 && arrived < 1.0);
        assert_eq!(toast_motion(1.0, 3.2), (1.0, 1.0));
        let (alpha, arrived) = toast_motion(3.0, 3.2);
        assert!(alpha > 0.0 && alpha < 1.0);
        assert_eq!(arrived, 1.0, "it fades where it stands");
        assert_eq!(toast_motion(3.2, 3.2).0, 0.0);
    }
}

#[cfg(test)]
mod toast_wake_tests {
    use super::*;
    use std::time::Duration;

    /// Toasts ask for frames only while one fades in or out, and wait for
    /// the next fade otherwise.
    #[test]
    fn toasts_wake_the_window_only_to_fade() {
        let wake = |ages: &[f32]| toast_wake(ages.iter().map(|age| (*age, 3.2)));
        assert_eq!(wake(&[]), None);
        assert_eq!(wake(&[0.05]), Some(Duration::ZERO));
        let held = wake(&[1.0]).unwrap().as_secs_f32();
        assert!((held - 1.8).abs() < 1e-3, "{held}");
        assert_eq!(wake(&[1.0, 2.9]), Some(Duration::ZERO));
    }
}

#[cfg(test)]
mod window_chrome_tests {
    use super::*;
    use fastframe_titlebar::Footprint;

    /// Windows' three buttons in its 48-point header.
    const BUTTONS: Footprint = Footprint {
        left: 0.0,
        right: 3.0 * 36.0 + 5.0,
        height: theme::CUSTOM_TOP_BAR_HEIGHT,
    };

    /// The traffic lights share the top bar's row, so the macOS header is
    /// one bar tall rather than the bar under AppKit's strip (roadmap 7.19).
    /// Pages drawn edge to edge keep them in the native strip, whatever the
    /// zoom.
    #[test]
    fn the_traffic_lights_centre_in_the_top_bar_row() {
        assert_eq!(
            traffic_light_row_for(WindowTop::Header, 1.0),
            theme::top_bar_height()
        );
        assert_eq!(
            traffic_light_row_for(WindowTop::Header, 1.5),
            theme::top_bar_height(),
            "the bar scales with zoom, so its height in points does not change"
        );
        assert_eq!(traffic_light_row_for(WindowTop::Edge, 1.0), 28.0);
        assert_eq!(traffic_light_row_for(WindowTop::Edge, 2.0), 14.0);

        let ctx = egui::Context::default();
        assert_eq!(header_drag_height(&ctx, true), theme::top_bar_height());
        assert_eq!(
            header_drag_height(&ctx, false),
            theme::top_bar_height() + theme::titlebar_inset(&ctx)
        );
    }

    #[test]
    fn the_side_panels_drag_a_window_without_a_native_title_bar() {
        assert!(titlebar_spans_window(true, false));
        assert!(titlebar_spans_window(false, true));
        assert!(!titlebar_spans_window(false, false));
    }

    #[test]
    fn caption_space_belongs_to_the_outermost_header() {
        let values = |footprint, queue, now_playing| {
            let space = controls_reservation(footprint, queue, now_playing, f32::INFINITY);
            [
                space.topbar_width,
                space.topbar_top,
                space.queue_top,
                space.now_playing_top,
            ]
        };
        let [width, height] = [BUTTONS.right, BUTTONS.height];
        // The top bar spans the window, over any open side panel.
        let _ = height;
        for (queue, now_playing) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(values(BUTTONS, queue, now_playing), [width, 0.0, 0.0, 0.0]);
        }
        // No buttons on the right: full screen, the native frame, macOS's
        // traffic lights, or a GNOME layout with them all on the left.
        let none = Footprint {
            left: 50.0,
            ..Footprint::default()
        };
        for (queue, now_playing) in [(false, false), (true, false), (false, true)] {
            assert_eq!(values(none, queue, now_playing), [0.0; 4]);
        }
    }

    #[test]
    fn minimum_windows_window_stacks_caption_space_above_the_topbar() {
        let available = 760.0 - 250.0;
        let space = controls_reservation(BUTTONS, false, false, available);
        assert_eq!(space.topbar_width, 0.0);
        assert_eq!(space.topbar_top, BUTTONS.height);

        let inline =
            controls_reservation(BUTTONS, false, false, TOPBAR_MIN_CONTENT + BUTTONS.right);
        assert_eq!(inline.topbar_width, BUTTONS.right);
        assert_eq!(inline.topbar_top, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panel sliding in or out keeps its own width and is cut off at the
    /// page's edge and the window's, and the page beside it only moves one
    /// way, even when the slide turns round part way. Settled, it asks for no
    /// more frames.
    #[test]
    fn a_sliding_panel_keeps_to_its_place() {
        const WINDOW: f32 = 800.0;
        const WIDTH: f32 = 300.0;
        const MARGIN: f32 = 10.0;
        let ctx = Context::default();
        crate::motion::apply(&ctx, false);
        let mut time = 0.0;
        // The page's width, and whether another frame is wanted at once.
        let mut draw = |open: bool| {
            time += 1.0 / 60.0;
            let mut page = 0.0;
            let mut inside = None;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(WINDOW, 600.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                inside = None;
                let panel = egui::Panel::right("slides")
                    .resizable(false)
                    .default_size(WIDTH)
                    .size_range(WIDTH..=WIDTH)
                    .show_separator_line(false);
                let frame = Frame::new().inner_margin(Margin::same(MARGIN as i8));
                sliding_panel(ui, "slides", open, WIDTH, panel, frame, |ui| {
                    ui.label("Queue");
                    inside = Some((ui.max_rect(), ui.clip_rect()));
                });
                page = ui.available_rect_before_wrap().width();
            });
            output.textures_delta.clear();
            if let Some((content, clip)) = inside {
                assert!(
                    (content.width() - (WIDTH - 2.0 * MARGIN)).abs() < 1.0,
                    "its text never reflows: {content:?}"
                );
                assert!(
                    (content.left() - MARGIN - page).abs() < 1.0,
                    "it starts where the page ends: {content:?} beside {page}"
                );
                assert!(
                    clip.left() >= page - 1.0 && clip.right() <= WINDOW,
                    "it is cut off at its place: {clip:?} beside {page}"
                );
            }
            let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            (page, delay.is_zero())
        };
        for _ in 0..5 {
            draw(false);
        }
        assert_eq!(draw(false), (WINDOW, false));

        let mut page = WINDOW;
        for _ in 0..6 {
            let (now, _) = draw(true);
            assert!(now <= page, "opening, the page only narrows");
            page = now;
        }
        assert!(
            page > WINDOW - WIDTH && page < WINDOW,
            "part way in: {page}"
        );
        // The pointer changes its mind. The panel's speed carries it on a
        // little, so the page turns round within a few frames.
        let (turned, _) = draw(false);
        assert!((turned - page).abs() < 0.15 * WIDTH, "{page} to {turned}");
        for _ in 0..60 {
            draw(false);
        }
        assert_eq!(draw(false), (WINDOW, false));

        for _ in 0..60 {
            draw(true);
        }
        assert_eq!(draw(true), (WINDOW - WIDTH, false));
    }

    #[test]
    fn double_click_distinguishes_a_dismissed_suggestion_from_the_row_below() {
        let row = Id::unique("playlist-row");
        for (first, popup, changed) in [
            (Some(Id::unique("suggestion")), false, true),
            (Some(row), false, false),
            (None, false, false),
            (None, true, true),
        ] {
            let ctx = Context::default();
            let pos = pos2(30.0, 30.0);
            let draw = |id: Option<Id>, popup, click| {
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if click {
                    events.extend([true, false].map(|pressed| egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    }));
                }
                let mut result = None;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        if popup {
                            egui::Area::new(search_dropdown::state_id())
                                .order(egui::Order::Foreground)
                                .fixed_pos(egui::Pos2::ZERO)
                                .sense(egui::Sense::hover())
                                .show(&ctx, |ui| ui.set_min_size(vec2(100.0, 60.0)));
                        }
                        if let Some(id) = id {
                            let response = ui.interact(
                                Rect::from_min_size(egui::Pos2::ZERO, vec2(100.0, 60.0)),
                                id,
                                egui::Sense::click(),
                            );
                            if response.double_clicked() {
                                result = Some(double_click_changed_target(&response));
                            }
                        }
                        remember_click_target(&ctx);
                    },
                );
                output.textures_delta.clear();
                result
            };
            draw(first, popup, false);
            draw(first, popup, true);
            draw(Some(row), false, false);
            assert_eq!(draw(Some(row), false, true), Some(changed));
        }
    }

    #[test]
    fn panel_minimum_fits_a_portrait_monitor() {
        let desired = main_min_width(700.0, SIDEBAR_MIN_WIDTH, true, None);
        assert!(desired > 1080.0);
        for monitor in [1080.0, 864.0] {
            let width = main_min_width(700.0, SIDEBAR_MIN_WIDTH, true, Some(monitor));
            assert_eq!(width, desired.min(monitor - 16.0));
            assert!(width < monitor);
        }
        assert_eq!(
            main_min_width(700.0, SIDEBAR_MIN_WIDTH, true, Some(2560.0)),
            desired
        );
        for monitor in [0.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                main_min_width(700.0, SIDEBAR_MIN_WIDTH, true, Some(monitor)),
                desired
            );
        }
        assert_eq!(main_min_width(0.0, 0.0, false, None), 760.0);
        assert_eq!(
            main_min_width(700.0, SIDEBAR_MIN_WIDTH, true, Some(720.0)),
            760.0
        );
    }

    /// A page fades from its cover's colour while art tints the interface,
    /// otherwise from the palette's own wash, and from nothing when the
    /// palette has none.
    #[test]
    fn the_header_fades_from_the_art_or_the_palettes_wash() {
        let mut palette = theme::Palette::dark();
        assert_eq!(header_wash(&palette, false, None), None);

        let art = Color32::from_rgb(0x50, 0x38, 0xc8);
        let (page, _) = header_wash(&palette, false, Some(art)).unwrap();
        let (overview, _) = header_wash(&palette, true, Some(art)).unwrap();
        assert_eq!(page, blend(palette.panel, art, 0.85));
        assert_eq!(overview, blend(palette.panel, art, 0.45));

        palette.tint = Color32::from_black_alpha(24);
        assert_eq!(
            header_wash(&palette, false, None),
            Some((palette.tint, Color32::TRANSPARENT))
        );
        assert_eq!(
            header_wash(&palette, false, Some(art)).unwrap().0,
            page,
            "art wins over the wash"
        );
    }

    /// The wash sits at the top of an unscrolled page and leaves with the
    /// hero as the page scrolls, instead of staying behind the page.
    #[test]
    fn the_header_wash_scrolls_away_with_the_page() {
        let panel = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        assert_eq!(header_rect(panel, 0.0).min, panel.min);
        assert_eq!(header_rect(panel, 0.0).width(), 800.0);
        assert_eq!(header_rect(panel, 120.0).min.y, panel.min.y - 120.0);
        assert_eq!(header_rect(panel, 120.0).max.y, panel.min.y + 220.0);
        assert!(
            header_rect(panel, 400.0).max.y < panel.min.y,
            "gone once scrolled past"
        );
        assert_eq!(
            header_rect(panel, -5.0).min,
            panel.min,
            "no overscroll bounce"
        );
    }

    /// The header casts a shadow only on a page scrolled under it, and it
    /// is black in both themes, never the page's own colour.
    #[test]
    fn the_header_shadow_appears_once_the_page_scrolls() {
        let ctx = egui::Context::default();
        let page = Rect::from_min_size(egui::pos2(0.0, 80.0), vec2(800.0, 600.0));
        let shadows = |scrolled: f32, dark: bool| {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                header_shadow(ui, page, scrolled, dark);
            });
            output.textures_delta.clear();
            output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Mesh(mesh) => Some(mesh.vertices.clone()),
                    _ => None,
                })
                .flatten()
                .collect::<Vec<_>>()
        };
        assert!(
            shadows(0.0, true).is_empty(),
            "nothing at the top of the page"
        );
        for dark in [true, false] {
            let vertices = shadows(40.0, dark);
            let top = vertices
                .iter()
                .find(|vertex| vertex.pos.y == page.top())
                .expect("a shadow along the page's top edge");
            assert!(top.color.a() > 0);
            assert_eq!((top.color.r(), top.color.g(), top.color.b()), (0, 0, 0));
        }
    }
}
