//! The left panel: navigation and Your Library.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Rect, Sense, Vec2, pos2, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::{
    Action, AlbumAddTarget, Dialog, DragAlbum, DragEntry, DragTrack, Loadable, Page,
};
use crate::settings::{LIKED_SONGS_KEY, LibraryShelf as Filter, LibrarySort};
use crate::theme::{self, Icon, Palette};

const DEFAULT_ROW_HEIGHT: f32 = 60.0;
const COMPACT_ROW_HEIGHT: f32 = 32.0;
/// The cover rail's width, and the least it may be squeezed to.
pub(crate) const RAIL_WIDTH: f32 = 84.0;
pub(crate) const RAIL_MIN_WIDTH: f32 = 72.0;
/// Cover size of the settled rail.
const RAIL_COVER: f32 = 48.0;
/// Settled rail row allocation, plus the two-point gap under each cover.
const RAIL_ROW: f32 = 56.0;
const RAIL_ROW_GAP: f32 = 2.0;
/// How long the library takes to fold into the rail, or open again.
const RAIL_FOLD_SECONDS: f32 = 0.28;

struct Entry {
    image: Option<String>,
    grid_image: Option<String>,
    name: String,
    subtitle: String,
    grid_subtitle: String,
    page: Page,
    uri: String,
    round: bool,
    liked: bool,
    /// The account's own playlist: the one it may rename and delete.
    owned: bool,
    /// A playlist the account may drop songs on.
    editable: bool,
    playlist_index: Option<usize>,
    /// A folder row: its rootlist id, whether it is rolled up, and how
    /// many playlists it holds.
    folder: Option<(String, bool, usize)>,
    /// How deep inside folders the row sits, for the indent.
    depth: u8,
    added_at: Option<i64>,
}

impl Entry {
    fn ordering_key(&self) -> &str {
        if self.liked {
            LIKED_SONGS_KEY
        } else {
            &self.uri
        }
    }
}

/// The context a library row plays, matching the cover play button and the
/// right-click menu. Liked Songs has no URI of its own and plays the
/// account's collection instead.
fn entry_play_uri(app: &App, entry: &Entry) -> Option<String> {
    if entry.liked {
        app.user
            .as_ref()
            .map(|user| crate::link::liked_songs_uri(&user.id))
    } else if entry.uri.is_empty() {
        None
    } else {
        Some(entry.uri.clone())
    }
}

fn entry_is_playing_context(entry: &Entry, context: Option<&str>) -> bool {
    if entry.liked {
        context.is_some_and(|context| context.ends_with(":collection"))
    } else {
        !entry.uri.is_empty() && context == Some(entry.uri.as_str())
    }
}

fn cover_play_button(
    app: &mut App,
    ui: &mut egui::Ui,
    entry: &Entry,
    index: usize,
    cover_rect: Rect,
    parent: &egui::Response,
    current_context: bool,
) -> bool {
    let Some(uri) = entry_play_uri(app, entry) else {
        return false;
    };
    // The control pauses only while this context is actually playing; a
    // paused one keeps the play glyph, but pressing it resumes in place
    // instead of restarting the context.
    let playing = current_context && app.believed_playing();
    let play = ui.interact(
        cover_rect,
        ui.scope_id().with(("library-cover-play", index)),
        Sense::click(),
    );
    let play_hover = play.hovered();
    let name = if playing {
        gettext(app.locale, "Pause {name}")
    } else {
        gettext(app.locale, "Play {name}")
    }
    .replace("{name}", &entry.name);
    play.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &name));
    theme::focus_ring(ui, &play);
    let shown = play_hover || parent.hovered() || play.has_focus();
    let shown = crate::motion::fade(ui, play.id, shown);
    let lit = crate::motion::fade(ui, play.id.with("lit"), play_hover);
    if shown > 0.0 {
        let radius = if entry.round {
            (cover_rect.width() / 2.0).min(127.0) as u8
        } else {
            6
        };
        ui.painter().rect_filled(
            cover_rect,
            CornerRadius::same(radius),
            egui::Color32::from_black_alpha((120.0 * shown) as u8),
        );
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let icon_size = (cover_rect.width() * 0.24).clamp(18.0, 26.0);
        icon.image(
            crate::motion::mix(egui::Color32::WHITE, app.palette.accent, lit).gamma_multiply(shown),
            icon_size,
        )
        .paint_at(
            ui,
            Rect::from_center_size(
                cover_rect.center() + theme::play_glyph_offset(icon, icon_size),
                Vec2::splat(icon_size),
            ),
        );
    }
    if !play.clicked() {
        return false;
    }
    // The first click of a double click plays; the second must not play again.
    if !play.double_clicked() {
        if current_context {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri,
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    true
}

fn grid_play_rect(cover_rect: Rect) -> Rect {
    let size = (cover_rect.width() * 0.3).clamp(32.0, 44.0);
    let inset = LIBRARY_ITEM_PADDING + size / 2.0;
    Rect::from_center_size(
        pos2(cover_rect.right() - inset, cover_rect.bottom() - inset),
        Vec2::splat(size),
    )
}

fn grid_pin_rect(cover_rect: Rect) -> Rect {
    Rect::from_center_size(cover_rect.left_top() + Vec2::splat(12.0), Vec2::splat(20.0))
}

fn grid_play_button(
    app: &mut App,
    ui: &mut egui::Ui,
    entry: &Entry,
    cover_rect: Rect,
    parent: &egui::Response,
    playing_here: bool,
) -> bool {
    let Some(uri) = entry_play_uri(app, entry) else {
        return false;
    };
    let rect = grid_play_rect(cover_rect);
    let size = rect.width();
    let button = ui.interact(
        rect,
        ui.scope_id().with("library-grid-play"),
        Sense::click(),
    );
    let playing = playing_here && app.believed_playing();
    let label = if playing {
        // Translators: The play button on a Library card. {name} is the playlist, album, artist, or podcast.
        gettext(app.locale, "Pause {name}")
    } else {
        // Translators: The play button on a Library card. {name} is the playlist, album, artist, or podcast.
        gettext(app.locale, "Play {name}")
    }
    .replace("{name}", &entry.name);
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label.clone())
    });
    let shown = parent.hovered() || button.hovered() || playing_here || button.has_focus();
    let shown = crate::motion::fade(ui, button.id.with("shown"), shown);
    if shown > 0.0 {
        // It comes up into its corner, as the cards' on a page do.
        let rect = rect.translate(egui::vec2(0.0, 6.0 * (1.0 - shown)));
        let mut faded = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        faded.multiply_opacity(shown);
        let ui = &mut faded;
        let lit = crate::motion::fade(ui, button.id, button.hovered());
        let fill = crate::motion::mix(app.palette.accent, app.palette.accent_hover, lit);
        ui.painter().add(
            egui::epaint::Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: egui::Color32::from_black_alpha(90),
            }
            .as_shape(rect, egui::CornerRadius::same(127)),
        );
        ui.painter().circle_filled(rect.center(), size / 2.0, fill);
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let icon_size = size * 0.42;
        icon.image(app.palette.on_accent, icon_size).paint_at(
            ui,
            Rect::from_center_size(
                rect.center() + theme::play_glyph_offset(icon, icon_size),
                Vec2::splat(icon_size),
            ),
        );
    }
    if !button.clicked() {
        return false;
    }
    if playing_here {
        app.actions.push(Action::TogglePlay);
    } else {
        app.actions.push(Action::PlayContext {
            uri,
            offset_uri: None,
            offset_index: None,
        });
    }
    true
}

fn finish_entry_interaction(
    app: &mut App,
    ui: &mut egui::Ui,
    response: &egui::Response,
    entry: &Entry,
    cover_took_click: bool,
    custom_order: bool,
    drop_allowed: bool,
) {
    if response.hovered()
        && let Some(image) = &entry.image
    {
        app.actions.push(Action::PrepareTint(image.clone()));
    }
    if !entry.ordering_key().is_empty() && response.drag_started_by(egui::PointerButton::Primary) {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            DragEntry {
                uri: entry.ordering_key().to_string(),
                title: entry.name.clone(),
                image: entry.image.clone(),
            },
        );
    }
    if drop_allowed
        && (entry.liked || entry.editable)
        && egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx())
        && let Some(track) = response.dnd_release_payload::<DragTrack>()
    {
        if entry.liked {
            app.actions.push(Action::SetSavedMany {
                uris: track
                    .items
                    .iter()
                    .map(|item| item.uri().to_string())
                    .collect(),
                saved: true,
            });
        } else if let Page::Playlist(id) = &entry.page {
            app.actions.push(Action::AddToPlaylist {
                playlist_id: id.clone(),
                playlist_name: entry.name.clone(),
                items: track.items.clone(),
            });
        }
    }
    if drop_allowed
        && (entry.liked || entry.editable)
        && egui::DragAndDrop::has_payload_of_type::<DragAlbum>(ui.ctx())
        && let Some(album) = response.dnd_release_payload::<DragAlbum>()
    {
        let target = if entry.liked {
            Some(AlbumAddTarget::LikedSongs)
        } else if let Page::Playlist(id) = &entry.page {
            Some(AlbumAddTarget::Playlist {
                id: id.clone(),
                name: entry.name.clone(),
                position: None,
            })
        } else {
            None
        };
        if let Some(target) = target {
            app.actions.push(Action::AddAlbumToTarget {
                album: album.as_ref().clone(),
                target,
            });
        }
    }
    theme::focus_ring(ui, response);
    if response.clicked() && !cover_took_click {
        if let Some((folder_id, _, _)) = &entry.folder {
            app.actions
                .push(Action::ToggleLibraryFolder(folder_id.clone()));
        } else {
            app.actions.push(Action::Open(entry.page.clone()));
        }
    }
    if !app.settings.sidebar_grid
        && response.double_clicked()
        && entry.folder.is_none()
        && !cover_took_click
        && let Some(uri) = entry_play_uri(app, entry)
    {
        app.actions.push(Action::PlayContext {
            uri,
            offset_uri: None,
            offset_index: None,
        });
    }
    entry_menu(app, response, entry, custom_order);
    crate::autoscroll::row(ui, response);
}

fn dragging_playlist_add(ctx: &egui::Context) -> bool {
    egui::DragAndDrop::has_payload_of_type::<DragTrack>(ctx)
        || egui::DragAndDrop::has_payload_of_type::<DragAlbum>(ctx)
}

fn accepts_playlist_add_drop(ctx: &egui::Context, entry: &Entry) -> bool {
    (entry.liked || entry.editable) && dragging_playlist_add(ctx)
}

fn liked_entry(app: &App) -> Entry {
    let liked_total = app.liked_songs_total();
    let subtitle = match liked_total {
        Some(total) => app.locale.liked_song_count(total),
        None => gettext(app.locale, "Playlist").into_owned(),
    };
    let grid_subtitle = liked_total.map_or_else(String::new, |total| app.locale.song_count(total));
    Entry {
        image: None,
        grid_image: None,
        name: gettext(app.locale, "Liked Songs").into_owned(),
        subtitle,
        grid_subtitle,
        page: Page::LikedSongs,
        uri: String::new(),
        round: false,
        liked: true,
        owned: false,
        editable: false,
        playlist_index: None,
        folder: None,
        depth: 0,
        added_at: None,
    }
}

pub(crate) fn selected_sort(app: &App, shelf: Filter) -> LibrarySort {
    if let Some(sort) = app.settings.library_sort.get(&shelf).copied()
        && sort.supports(shelf)
    {
        return sort;
    }
    if shelf != Filter::Playlists {
        LibrarySort::Library
    } else if !app.settings.sidebar_order.is_empty() {
        LibrarySort::Local
    } else if app
        .rootlist
        .iter()
        .any(|row| matches!(row, crate::player::RootlistEntry::FolderStart { .. }))
    {
        LibrarySort::Spotify
    } else {
        LibrarySort::RecentlyPlayed
    }
}

/// Offer only the sort modes supported by this shelf and queue the selected change.
fn sort_menu(app: &mut App, ui: &mut egui::Ui, shelf: Filter, selected: LibrarySort) {
    let locale = app.locale;
    let labels = [
        (LibrarySort::Library, gettext(locale, "Library order")),
        (
            LibrarySort::RecentlyPlayed,
            gettext(locale, "Recently played"),
        ),
        (LibrarySort::Name, gettext(locale, "Name")),
        (
            LibrarySort::RecentlyAdded,
            gettext(locale, "Recently added"),
        ),
        (LibrarySort::Local, gettext(locale, "Local custom order")),
        (
            LibrarySort::Spotify,
            gettext(locale, "Spotify custom order"),
        ),
    ];
    let label = &labels
        .iter()
        .find(|(sort, _)| *sort == selected)
        .expect("sort label")
        .1;
    let caption = if selected == LibrarySort::RecentlyPlayed {
        gettext(locale, "Recents")
    } else {
        label.clone()
    };
    let response = ui
        .add(
            egui::Button::new(
                egui::RichText::new(caption.as_ref())
                    .font(theme::medium(13.0))
                    .color(app.palette.secondary),
            )
            .truncate()
            .frame(false)
            .min_size(vec2(0.0, 28.0)),
        )
        .on_hover_text(label.as_ref());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label.as_ref())
    });
    fastframe_ui::Menu::new().show(&response, |ui| {
        for (sort, label) in &labels {
            if !sort.supports(shelf)
                || (*sort == LibrarySort::Library && shelf == Filter::Playlists)
                || (*sort == LibrarySort::Local && app.settings.sidebar_order.is_empty())
            {
                continue;
            }
            if ui
                .add(fastframe_ui::MenuItem::new(label.as_ref()).checked(*sort == selected))
                .clicked()
            {
                app.actions
                    .push(Action::SetLibrarySort { shelf, sort: *sort });
            }
        }
    });
}

fn saved_time(value: Option<&str>) -> Option<i64> {
    value
        .and_then(|text| text.parse::<jiff::Timestamp>().ok())
        .map(|time| time.as_millisecond())
}

/// Build the ranks once per frame, keeping the first occurrence just as
/// `position` did. Searching the whole order from a sort comparator makes
/// scrolling a large library quadratic even when only visible rows are drawn.
fn first_ranks<'a>(
    keys: impl Iterator<Item = &'a str>,
) -> std::collections::HashMap<&'a str, usize> {
    let mut ranks = std::collections::HashMap::new();
    for (rank, key) in keys.enumerate() {
        ranks.entry(key).or_insert(rank);
    }
    ranks
}

/// Applies the selected library order, then places pins first in their saved
/// order. New playlists precede a saved local arrangement, and pinned playlists
/// are shown at the top level rather than inside their folders.
fn order_entries(app: &App, shelf: Filter, sort: LibrarySort, entries: &mut [Entry]) {
    match sort {
        LibrarySort::Name => {
            // Each row sorts under the folders that hold it: its key is the
            // path of names down to it, so a folder's rows follow the folder
            // in name order and the folders sort among their siblings.
            // A path holds the rows' places rather than their names, so no
            // name is copied for every row below it.
            let order = {
                let names: Vec<(String, &str)> = entries
                    .iter()
                    .map(|entry| {
                        let id = match &entry.folder {
                            Some((id, _, _)) => id.as_str(),
                            None => entry.uri.as_str(),
                        };
                        (entry.name.to_lowercase(), id)
                    })
                    .collect();
                let mut folders: Vec<usize> = Vec::new();
                let paths: Vec<Vec<usize>> = entries
                    .iter()
                    .enumerate()
                    .map(|(index, entry)| {
                        folders.truncate(entry.depth as usize);
                        let mut path = folders.clone();
                        path.push(index);
                        if entry.folder.is_some() {
                            folders.push(index);
                        }
                        path
                    })
                    .collect();
                let mut order: Vec<usize> = (0..entries.len()).collect();
                order.sort_by(|a, b| {
                    let a = paths[*a].iter().map(|index| &names[*index]);
                    let b = paths[*b].iter().map(|index| &names[*index]);
                    a.cmp(b)
                });
                order
            };
            permute(entries, &order);
        }
        LibrarySort::RecentlyPlayed => {
            let ranks = first_ranks(app.recent_contexts.iter().map(String::as_str));
            let liked_uri = app.user_id().map(crate::link::liked_songs_uri);
            entries.sort_by_cached_key(|entry| {
                let key = if entry.liked {
                    liked_uri.as_deref()
                } else {
                    Some(entry.uri.as_str())
                };
                key.and_then(|key| ranks.get(key))
                    .copied()
                    .unwrap_or(usize::MAX)
            });
        }
        LibrarySort::RecentlyAdded => entries
            .sort_by_key(|entry| (entry.added_at.is_none(), std::cmp::Reverse(entry.added_at))),
        LibrarySort::Local => {
            let ranks = first_ranks(app.settings.sidebar_order.iter().map(String::as_str));
            entries.sort_by_cached_key(|entry| match ranks.get(entry.ordering_key()) {
                Some(&rank) => (1, rank),
                None => (0, entry.playlist_index.unwrap_or(0)),
            });
        }
        LibrarySort::Spotify if !entries.iter().any(|entry| entry.folder.is_some()) => {
            let ranks = first_ranks(app.rootlist.iter().filter_map(|row| match row {
                crate::player::RootlistEntry::Playlist(uri) => Some(uri.as_str()),
                _ => None,
            }));
            entries.sort_by_cached_key(|entry| {
                (
                    entry.liked,
                    ranks.get(entry.uri.as_str()).copied().unwrap_or(usize::MAX),
                )
            });
        }
        LibrarySort::Spotify => entries.sort_by_key(|entry| entry.liked),
        LibrarySort::Library => {}
    }
    let pins = app.settings.library_pins();
    let ranks = first_ranks(pins.iter().map(String::as_str));
    entries.sort_by_cached_key(|entry| {
        ranks
            .get(entry.ordering_key())
            .copied()
            .unwrap_or(usize::MAX)
    });
    if shelf == Filter::Playlists {
        for entry in entries {
            if app.settings.pinned_contexts.contains(&entry.uri) {
                entry.depth = 0;
            }
        }
    }
}

/// Puts `entries[order[i]]` at position `i`.
fn permute<T>(entries: &mut [T], order: &[usize]) {
    let mut place: Vec<usize> = vec![0; order.len()];
    for (to, &from) in order.iter().enumerate() {
        place[from] = to;
    }
    for start in 0..entries.len() {
        while place[start] != start {
            let to = place[start];
            entries.swap(start, to);
            place.swap(start, to);
        }
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let fold = rail_fold(ui, app.settings.sidebar_rail);
    let settled_rail = fold >= 1.0;
    let settled_open = fold <= 0.0;
    // Maximizing the library is temporary. Keep the chosen width for Restore.
    let expanded = settled_open && library_expanded(ui);
    let expanded_art = fold < 1.0 && has_expanded_art(app);
    // The top bar spans the window above the sidebar and leaves room for
    // the window's buttons, so the first row starts under it.
    let top = 12;
    let beside = if app.show_queue_panel || app.show_now_playing_panel || app.show_friends_panel {
        theme::SIDE_PANEL_MIN_WIDTH
    } else {
        0.0
    };
    let open_width = if library_expanded(ui) {
        600.0
    } else {
        app.settings.sidebar_width
    };
    let (range, chosen) = if settled_rail {
        (RAIL_MIN_WIDTH..=96.0, RAIL_WIDTH)
    } else if settled_open {
        (
            super::SIDEBAR_MIN_WIDTH..=600.0,
            if expanded {
                600.0
            } else {
                app.settings.sidebar_width
            },
        )
    } else {
        (
            RAIL_MIN_WIDTH..=open_width.max(RAIL_WIDTH).max(96.0),
            lerp(open_width, RAIL_WIDTH, fold),
        )
    };
    let room = ui.available_width() - super::topbar::least_width(ui.ctx()) - beside;
    let open_inner = open_inner_width(fit_open_width(open_width, room));
    let fit = super::yielding_panel(ui, "sidebar", range, chosen, room);
    let gap = super::CARD_GAP as i8;
    let margin = Margin {
        left: lerp_i8(12, 4, fold) + gap,
        right: lerp_i8(8, 4, fold),
        top: top + gap,
        bottom: if expanded_art && settled_open { 0 } else { 8 } + gap,
    };
    let panel = egui::Panel::left("sidebar")
        .resizable(settled_open)
        .default_size(chosen)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(Frame::new().fill(palette.window).inner_margin(margin));
    let response = panel.show(ui, |ui| {
        // Spotify's card: the window's colour around it on the left, top
        // and bottom; the page's card keeps the gap on its right.
        let gap = super::CARD_GAP;
        let outer = Rect::from_min_max(
            ui.max_rect().min - vec2(f32::from(margin.left), f32::from(margin.top)),
            ui.max_rect().max + vec2(f32::from(margin.right), f32::from(margin.bottom)),
        );
        let card = Rect::from_min_max(outer.min + vec2(gap, gap), outer.max - vec2(0.0, gap));
        ui.painter().add(super::shape::filled(
            card,
            super::CARD_RADIUS,
            palette.panel,
        ));
        capture_rail_switch(ui, app, open_inner);
        if settled_rail {
            rail_contents(app, ui);
        } else if settled_open {
            let art_rect = expanded_art.then(|| expanded_art_rect(ui));
            show_library(app, ui, art_rect);
        } else {
            fold_contents(app, ui, fold, open_inner);
        }
    });
    if settled_open {
        remember_library_width(app, ui, response.response.rect.width(), expanded, &fit);
    }
    if settled_open || settled_rail {
        ui.data_mut(|data| {
            data.remove_temp::<bool>(egui::Id::unique("sidebar-fold-scroll-armed"));
            data.remove_temp::<f32>(egui::Id::unique("sidebar-fold-applied"));
            data.remove_temp::<bool>(fold_user_scroll_id());
        });
        let _ = note_fold_scroll_input(ui);
        if !fold_residual_scroll(ui) {
            ui.data_mut(|data| {
                data.remove_temp::<bool>(fold_residual_scroll_id());
            });
        }
    }
}

/// How far the library has folded into the cover rail: 0 open, 1 folded.
fn rail_fold(ui: &egui::Ui, rail: bool) -> f32 {
    ui.ctx().animate_bool_with_time(
        egui::Id::unique("sidebar-rail-fold"),
        rail,
        crate::motion::seconds(ui.ctx(), RAIL_FOLD_SECONDS),
    )
}

fn lerp(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * t
}

fn lerp_i8(from: i8, to: i8, t: f32) -> i8 {
    lerp(f32::from(from), f32::from(to), t).round() as i8
}

fn lerp_rect(from: Rect, to: Rect, t: f32) -> Rect {
    Rect::from_min_max(from.min.lerp(to.min, t), from.max.lerp(to.max, t))
}

/// The open library width after the page has taken the room it needs.
fn fit_open_width(chosen: f32, room: f32) -> f32 {
    let max = 600.0_f32.min(room).max(super::SIDEBAR_MIN_WIDTH);
    chosen.clamp(super::SIDEBAR_MIN_WIDTH, max)
}

fn open_inner_width(outer: f32) -> f32 {
    let gap = super::CARD_GAP;
    (outer - (12.0 + gap) - 8.0).max(RAIL_WIDTH)
}

fn rail_pitch(ui: &egui::Ui) -> f32 {
    RAIL_ROW + ui.spacing().item_spacing.y + RAIL_ROW_GAP
}

fn rail_header_height(ui: &egui::Ui) -> f32 {
    let spacing = ui.spacing().item_spacing.y;
    4.0 + 44.0 + spacing + 56.0 + spacing + 8.0
}

fn view_offset_id(salt: &str) -> egui::Id {
    egui::Id::unique(("sidebar-view-offset", salt))
}

fn remember_view_offset(ui: &egui::Ui, salt: &str, offset: f32) {
    ui.data_mut(|data| data.insert_temp(view_offset_id(salt), offset));
}

fn scroll_offset(ui: &egui::Ui, salt: &str) -> f32 {
    ui.data(|data| data.get_temp::<f32>(view_offset_id(salt)))
        .unwrap_or(0.0)
}

/// The offset this frame paints. Smooth scrolling can advance the stored
/// offset after that paint, so the next fold must not capture the later value.
fn painted_scroll_offset(ui: &egui::Ui, salt: &str, forced: Option<f32>) -> f32 {
    if let Some(offset) = forced {
        return offset;
    }
    // A middle-click scroll step is applied by this frame's `show`.
    if let Some(offset) = crate::autoscroll::pending_scroll_offset(ui, salt) {
        return offset;
    }
    let id = ui.make_persistent_id(egui::IdSalt::new(salt));
    egui::scroll_area::State::load(ui.ctx(), id)
        .map(|state| state.clamped_offset().y)
        .unwrap_or_else(|| scroll_offset(ui, salt))
}

fn pending_scroll_id() -> egui::Id {
    egui::Id::unique("sidebar-fold-scroll")
}

#[derive(Clone, Default)]
struct FoldScroll {
    page: Option<Page>,
    viewport_y: f32,
    fallback: f32,
}

fn remember_fold_scroll(ui: &egui::Ui, scroll: FoldScroll) {
    ui.data_mut(|data| data.insert_temp(pending_scroll_id(), scroll));
}

fn fold_scroll(ui: &egui::Ui) -> Option<FoldScroll> {
    ui.data(|data| data.get_temp::<FoldScroll>(pending_scroll_id()))
}

/// The entry a fold in flight keeps in place, for tests.
#[cfg(test)]
pub fn fold_anchor(ctx: &egui::Context) -> Option<Page> {
    ctx.data(|data| data.get_temp::<FoldScroll>(pending_scroll_id()))
        .and_then(|scroll| scroll.page)
}

fn take_fold_scroll(ui: &egui::Ui) -> Option<FoldScroll> {
    ui.data_mut(|data| data.remove_temp::<FoldScroll>(pending_scroll_id()))
}

fn anchored_offset(entry_top: f32, viewport_y: f32) -> f32 {
    (entry_top - viewport_y).max(0.0)
}

fn open_entry_top(index: usize, row_height: f32, grid: Option<GridLayout>) -> f32 {
    if let Some(grid) = grid {
        (index / grid.columns) as f32 * grid.row_height
    } else {
        index as f32 * row_height
    }
}

fn destination_scroll_offset(
    scroll: &FoldScroll,
    pages: &[Page],
    entry_top: impl Fn(usize) -> f32,
) -> f32 {
    scroll
        .page
        .as_ref()
        .and_then(|page| pages.iter().position(|candidate| candidate == page))
        .map(|index| anchored_offset(entry_top(index), scroll.viewport_y))
        .unwrap_or(scroll.fallback)
}

fn remember_library_width(
    app: &mut App,
    ui: &egui::Ui,
    width: f32,
    expanded: bool,
    fit: &super::PanelFit,
) {
    use egui::accesskit::Action as Resize;
    // AccessKit changes the splitter without a pointer drag, even when
    // the page is temporarily limiting the available panel width.
    let handle = ui.make_persistent_id("sidebar").with("__resize");
    let requested = ui.input(|input| {
        [Resize::Increment, Resize::Decrement, Resize::SetValue]
            .into_iter()
            .any(|action| input.num_accesskit_action_requests(handle, action) > 0)
    });
    if expanded {
        if !requested && !super::panel_dragged(ui, "sidebar") {
            return;
        }
        set_library_expanded(ui, false);
    }
    if (width - app.settings.sidebar_width).abs() > 1.0
        && (requested || super::panel_width_chosen(ui, "sidebar", fit))
    {
        app.settings.sidebar_width = width;
        app.actions.push(Action::SettingsChanged);
    }
}

/// The list reserves space for expanded artwork. Grid cards scroll behind it.
fn show_library(app: &mut App, ui: &mut egui::Ui, art_rect: Option<Rect>) {
    let grid = app.settings.sidebar_grid;
    if let Some(rect) = art_rect.filter(|_| !grid) {
        reserve_expanded_art(ui, rect);
    }
    contents(app, ui, art_rect.filter(|_| grid));
    if let Some(rect) = art_rect {
        if grid {
            paint_grid_art_mask(app, ui, rect);
        }
        paint_expanded_art(app, ui, rect);
    }
}

/// A library entry as the cover rail draws it.
struct RailEntry {
    image: Option<String>,
    label: String,
    page: Page,
    round: bool,
    icon: Option<Icon>,
}

/// The first few things in the library, enough to identify it at a glance.
fn rail_entries(app: &App) -> Vec<RailEntry> {
    // Choose the preview after ranking pins so even a playlist beyond the
    // first sixteen can appear at the top. None represents Liked Songs.
    let pins = app.settings.library_pins();
    let ranks = first_ranks(pins.iter().map(String::as_str));
    let mut preview = vec![None];
    if let Some(playlists) = app.library.playlists.get() {
        for (index, playlist) in playlists.iter().enumerate() {
            if index < 16 || ranks.contains_key(playlist.uri.as_str()) {
                preview.push(Some(playlist));
            }
        }
    }
    preview.sort_by_key(|item| {
        let key = item.map_or(LIKED_SONGS_KEY, |playlist| playlist.uri.as_str());
        ranks.get(key).copied().unwrap_or(usize::MAX)
    });
    let mut entries: Vec<_> = preview
        .into_iter()
        .take(17)
        .map(|item| match item {
            None => RailEntry {
                image: None,
                label: gettext(app.locale, "Liked Songs").into_owned(),
                page: Page::LikedSongs,
                round: false,
                icon: Some(Icon::HeartFilled),
            },
            Some(playlist) => RailEntry {
                image: pick_image(&playlist.images, 64).map(str::to_string),
                label: playlist.name.clone(),
                page: Page::Playlist(playlist.id.clone()),
                round: false,
                icon: None,
            },
        })
        .collect();
    for saved in app.library.albums.items.iter().take(8) {
        entries.push(RailEntry {
            image: pick_image(&saved.album.images, 64).map(str::to_string),
            label: saved.album.name.clone(),
            page: Page::Album(saved.album.id.clone()),
            round: false,
            icon: None,
        });
    }
    for artist in app.library.artists.items.iter().take(8) {
        entries.push(RailEntry {
            image: pick_image(&artist.images, 64).map(str::to_string),
            label: artist.name.clone(),
            page: Page::Artist(artist.id.clone()),
            round: true,
            icon: None,
        });
    }
    entries
}

/// Navigation and covers, in the narrow column Spotify keeps on the left.
fn rail_contents(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let page = app.page().clone();
    ui.add_space(4.0);
    // Home and Search live in the top bar, beside the search field.
    if rail_button(
        ui,
        &palette,
        Icon::Library,
        false,
        &gettext(locale, "Open Your Library"),
    )
    .clicked()
    {
        app.actions.push(Action::SetSidebarRail(false));
    }
    // Spotify's round plus under the Library button: it creates a
    // playlist, as the expanded sidebar's plus does.
    if rail_create_button(ui, &palette, &gettext(locale, "Create a playlist")).clicked() {
        app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
            name: String::new(),
            public: false,
            add_uris: Vec::new(),
        }));
    }
    ui.add_space(8.0);
    let entries = rail_entries(app);
    let mut rail_scroll = egui::ScrollArea::vertical()
        .id_salt("sidebar-rail")
        .auto_shrink([false, false]);
    if ignore_residual_scroll(ui) {
        rail_scroll = rail_scroll.scroll_source(egui::scroll_area::ScrollSource {
            mouse_wheel: false,
            ..Default::default()
        });
    }
    let mut forced = None;
    if let Some(scroll) = take_fold_scroll(ui) {
        let pages: Vec<_> = entries.iter().map(|entry| entry.page.clone()).collect();
        let pitch = rail_pitch(ui);
        let offset = destination_scroll_offset(&scroll, &pages, |index| index as f32 * pitch);
        forced = Some(offset);
        rail_scroll = rail_scroll.vertical_scroll_offset(offset);
    }
    let painted = painted_scroll_offset(ui, "sidebar-rail", forced);
    rail_scroll.show(ui, |ui| {
        for (index, entry) in entries.iter().enumerate() {
            let (row, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 56.0), egui::Sense::hover());
            let rect = Rect::from_center_size(row.center(), Vec2::splat(48.0));
            let response = ui.interact(
                rect,
                egui::Id::unique(("sidebar-rail-entry", index)),
                egui::Sense::click(),
            );
            if ui.is_rect_visible(rect) {
                if let Some(url) = entry.image.as_deref() {
                    super::widgets::paint_cover(
                        ui,
                        &palette,
                        Some(url),
                        rect,
                        if entry.round { 24.0 } else { 6.0 },
                        Icon::Music,
                        Some(app.backend.art()),
                    );
                } else {
                    ui.painter().rect_filled(
                        rect,
                        if entry.round { 24.0 } else { 6.0 },
                        palette.surface,
                    );
                    if let Some(icon) = entry.icon {
                        theme::paint_icon(ui, icon, rect, 20.0, palette.secondary);
                    }
                }
                if page == entry.page {
                    ui.painter().rect_stroke(
                        rect.expand(2.0),
                        if entry.round { 26.0 } else { 8.0 },
                        egui::Stroke::new(2.0, palette.text),
                        egui::StrokeKind::Outside,
                    );
                }
            }
            theme::focus_ring(ui, &response);
            if response.clicked() {
                app.actions.push(Action::Open(entry.page.clone()));
            }
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &entry.label)
            });
            response.on_hover_text(&entry.label);
            ui.add_space(2.0);
        }
    });
    remember_view_offset(ui, "sidebar-rail", painted);
}

/// The library shelf the sidebar is showing, after search, sort and pins.
struct LibraryShelf {
    entries: Vec<Entry>,
    loading: bool,
    error: Option<String>,
    more_page: Option<Page>,
}

fn current_library_filter(ui: &egui::Ui) -> Filter {
    ui.data(|data| data.get_temp::<Filter>(egui::Id::unique("sidebar-filter")))
        .unwrap_or_default()
}

/// The library mid-fold: covers keep their identity while the panel width,
/// cover size and labels move between the open shelf and the rail.
fn fold_contents(app: &mut App, ui: &mut egui::Ui, fold: f32, open_width: f32) {
    let palette = app.palette;
    let locale = app.locale;
    let start = fold_start(ui, app);
    let header_h = lerp(start.header, rail_header_height(ui), fold);
    let header_top = ui.cursor().top();
    let header_rect = Rect::from_min_size(
        pos2(ui.max_rect().left(), header_top),
        vec2(ui.available_width(), header_h),
    );
    // `add_space` matches the settled chrome: unlike `allocate_space`, it does
    // not add a second item-spacing gap before the covers.
    ui.add_space(header_h);
    if fold < 0.98 {
        let mut open = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        open.set_clip_rect(header_rect.intersect(ui.clip_rect()));
        open.multiply_opacity(1.0 - fold);
        open.disable();
        library_chrome(app, &mut open);
    }
    if fold > 0.02 {
        let mut rail = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        rail.set_clip_rect(header_rect.intersect(ui.clip_rect()));
        rail.multiply_opacity(fold);
        rail.add_space(4.0);
        if rail_button(
            &mut rail,
            &palette,
            Icon::Library,
            false,
            &gettext(locale, "Open Your Library"),
        )
        .clicked()
        {
            app.actions.push(Action::SetSidebarRail(false));
        }
        if rail_create_button(&mut rail, &palette, &gettext(locale, "Create a playlist")).clicked()
        {
            app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                name: String::new(),
                public: false,
                add_uris: Vec::new(),
            }));
        }
    }

    let shelf = collect_library(app, current_library_filter(ui));
    let rail = rail_entries(app);
    capture_fold_scroll(ui, app, &start, open_width, &shelf.entries, &rail);
    let items = fold_items(&shelf.entries, &rail);
    let page = app.page().clone();
    let pitch = rail_pitch(ui);
    let open_row = if start.compact {
        COMPACT_ROW_HEIGHT
    } else {
        DEFAULT_ROW_HEIGHT
    };
    let grid = start.grid.then(|| grid_layout(open_width));
    let mut fold_area = egui::ScrollArea::vertical()
        .id_salt("sidebar-fold")
        .auto_shrink([false, false]);
    if ignore_residual_scroll(ui) {
        // A wheel gesture that started before the fold keeps emitting smooth
        // deltas. Those must not move this new scroll area or rewrite the anchor.
        fold_area = fold_area.scroll_source(egui::scroll_area::ScrollSource {
            mouse_wheel: false,
            ..Default::default()
        });
    }
    if let Some(scroll) = fold_scroll(ui) {
        let offset = fold_anchor_offset(&scroll, &items, fold, open_row, grid, pitch);
        remember_fold_offset(ui, offset);
        fold_area = fold_area.vertical_scroll_offset(offset);
    }
    let output = fold_area.show(ui, |ui| {
        let width = ui.available_width();
        let open_count = shelf.entries.len();
        let open_height = if let Some(layout) = grid {
            layout.row_height * open_count.div_ceil(layout.columns) as f32
        } else {
            open_row * open_count as f32
        };
        let rail_height = pitch * rail.len() as f32;
        let height = lerp(open_height, rail_height, fold);
        let origin = ui.cursor().min;
        ui.allocate_space(vec2(width, height));
        for item in &items {
            let layout = FoldLayout {
                origin,
                open_width,
                open_row,
                grid,
                compact: start.compact,
                fold,
            };
            let open_cover = item
                .open_index
                .map(|index| open_cover_rect(layout, index, &shelf.entries[index]));
            let rail_cover = item.rail_index.map(|index| {
                let rail_row = Rect::from_min_size(
                    pos2(origin.x, origin.y + index as f32 * pitch),
                    vec2(width, RAIL_ROW),
                );
                Rect::from_center_size(rail_row.center(), Vec2::splat(RAIL_COVER))
            });
            let (cover, opacity) = match (open_cover, rail_cover) {
                (Some(open), Some(rail)) => (lerp_rect(open, rail, fold), 1.0),
                (Some(open), None) => (open, 1.0 - fold),
                (None, Some(rail)) => (rail, fold),
                (None, None) => continue,
            };
            if cover.width() < 1.0 || opacity <= 0.01 || !ui.is_rect_visible(cover.expand(4.0)) {
                continue;
            }
            let mut painter = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(cover)
                    .layout(Layout::top_down(Align::Min)),
            );
            painter.multiply_opacity(opacity);
            let image = if start.grid && fold < 0.5 {
                item.grid_image.as_deref().or(item.image.as_deref())
            } else {
                item.image.as_deref()
            };
            paint_library_cover(app, &painter, item, image, cover);
            if let Some(index) = item.open_index
                && fold < 0.85
            {
                paint_fold_label(ui, &palette, &shelf.entries[index], index, layout);
            }
            if item.folder.is_none() && page == item.page && fold > 0.5 {
                ui.painter().rect_stroke(
                    cover.expand(2.0),
                    if item.round {
                        cover.width() / 2.0 + 2.0
                    } else {
                        8.0
                    },
                    egui::Stroke::new(2.0, palette.text.gamma_multiply(fold * opacity)),
                    egui::StrokeKind::Outside,
                );
            }
            let response = ui.interact(
                cover,
                egui::Id::unique(("sidebar-fold-entry", item.key.as_str())),
                // Shown for a fifth of a second while a folder folds.
                Sense::CLICK,
            );
            if response.clicked() && item.folder.is_none() {
                app.actions.push(Action::Open(item.page.clone()));
            }
            response.on_hover_text(&item.name);
        }
    });
    remember_view_offset(ui, "sidebar-fold", output.state.clamped_offset().y);
    // The last fold frame can still receive a wheel event. Capture that offset
    // now so settlement restores the scrolled place rather than the fold start.
    if fold_user_scrolled(ui)
        && let Some(applied) = last_fold_offset(ui)
    {
        let actual = output.state.clamped_offset().y;
        if (actual - applied).abs() > 1.0 {
            remember_fold_scroll(
                ui,
                anchor_from_fold_offset(actual, &items, fold, open_row, grid, pitch),
            );
        }
    }
}

fn capture_rail_switch(ui: &egui::Ui, app: &mut App, open_width: f32) {
    let id = egui::Id::unique("sidebar-rail-was");
    let rail = app.settings.sidebar_rail;
    let previous = ui.data(|data| data.get_temp::<bool>(id));
    ui.data_mut(|data| data.insert_temp(id, rail));
    if previous.is_some_and(|was| was != rail) {
        let start = fold_start(ui, app);
        let shelf = collect_library(app, current_library_filter(ui));
        let rail_entries = rail_entries(app);
        capture_fold_scroll(ui, app, &start, open_width, &shelf.entries, &rail_entries);
        begin_fold_scroll(ui);
    }
}

fn fold_residual_scroll_id() -> egui::Id {
    egui::Id::unique("sidebar-fold-residual-scroll")
}

fn fold_user_scroll_id() -> egui::Id {
    egui::Id::unique("sidebar-fold-user-scroll")
}

fn begin_fold_scroll(ui: &egui::Ui) {
    let residual =
        ui.input(|input| input.is_scrolling() || input.smooth_scroll_delta.y.abs() > 0.0);
    ui.data_mut(|data| {
        data.insert_temp(fold_residual_scroll_id(), residual);
        data.insert_temp(fold_user_scroll_id(), false);
    });
}

fn fold_residual_scroll(ui: &egui::Ui) -> bool {
    ui.data(|data| data.get_temp::<bool>(fold_residual_scroll_id()))
        .unwrap_or(false)
}

fn fold_user_scrolled(ui: &egui::Ui) -> bool {
    ui.data(|data| data.get_temp::<bool>(fold_user_scroll_id()))
        .unwrap_or(false)
}

fn ignore_residual_scroll(ui: &egui::Ui) -> bool {
    note_fold_scroll_input(ui)
}

/// Note wheel or drag input that belongs to this fold, and report whether a
/// gesture from before the fold is still coasting.
fn note_fold_scroll_input(ui: &egui::Ui) -> bool {
    let fresh_wheel = ui.input(|input| {
        input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::MouseWheel { delta, source, .. }
                    if delta.y != 0.0 && *source != egui::MouseWheelSource::Momentum
            )
        })
    });
    let dragging = ui.input(|input| input.pointer.is_decidedly_dragging());
    let mut residual = fold_residual_scroll(ui);
    if fresh_wheel || dragging {
        residual = false;
        ui.data_mut(|data| {
            data.insert_temp(fold_residual_scroll_id(), false);
            data.insert_temp(fold_user_scroll_id(), true);
        });
    } else if residual
        && !ui.input(|input| input.is_scrolling() || input.smooth_scroll_delta.y.abs() > 0.0)
    {
        residual = false;
        ui.data_mut(|data| data.insert_temp(fold_residual_scroll_id(), false));
    }
    residual
}

fn last_fold_offset(ui: &egui::Ui) -> Option<f32> {
    ui.data(|data| data.get_temp::<f32>(egui::Id::unique("sidebar-fold-applied")))
}

fn remember_fold_offset(ui: &egui::Ui, offset: f32) {
    ui.data_mut(|data| data.insert_temp(egui::Id::unique("sidebar-fold-applied"), offset));
}

fn fold_item_top(
    item: &FoldItem,
    fold: f32,
    open_row: f32,
    grid: Option<GridLayout>,
    pitch: f32,
) -> Option<f32> {
    let open_top = item
        .open_index
        .map(|index| open_entry_top(index, open_row, grid));
    let rail_top = item.rail_index.map(|index| index as f32 * pitch);
    match (open_top, rail_top) {
        (Some(open), Some(rail)) => Some(lerp(open, rail, fold)),
        (Some(open), None) => Some(open),
        (None, Some(rail)) => Some(rail),
        (None, None) => None,
    }
}

fn anchor_from_fold_offset(
    offset: f32,
    items: &[FoldItem],
    fold: f32,
    open_row: f32,
    grid: Option<GridLayout>,
    pitch: f32,
) -> FoldScroll {
    let mut visible: Vec<_> = items
        .iter()
        .filter_map(|item| fold_item_top(item, fold, open_row, grid, pitch).map(|top| (item, top)))
        .collect();
    visible.sort_by(|left, right| left.1.total_cmp(&right.1));
    let first = visible
        .iter()
        .rposition(|(_, top)| *top <= offset + 1.0)
        .unwrap_or(0);
    let anchor = visible
        .iter()
        .skip(first)
        .find(|(item, _)| item.open_index.is_some() && item.rail_index.is_some())
        .or_else(|| visible.get(first));
    if let Some((item, top)) = anchor {
        FoldScroll {
            page: Some(item.page.clone()),
            viewport_y: *top - offset,
            fallback: offset,
        }
    } else {
        FoldScroll {
            page: None,
            viewport_y: 0.0,
            fallback: offset,
        }
    }
}

fn capture_fold_scroll(
    ui: &egui::Ui,
    app: &App,
    start: &FoldStart,
    open_width: f32,
    shelf: &[Entry],
    rail: &[RailEntry],
) {
    let id = egui::Id::unique("sidebar-fold-scroll-armed");
    let armed = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
    if armed {
        return;
    }
    let folding = app.settings.sidebar_rail;
    let source = if folding {
        "sidebar-list"
    } else {
        "sidebar-rail"
    };
    let fallback = scroll_offset(ui, source);
    let grid = start.grid.then(|| grid_layout(open_width));
    let open_row = if start.compact {
        COMPACT_ROW_HEIGHT
    } else {
        DEFAULT_ROW_HEIGHT
    };
    let pitch = rail_pitch(ui);
    let (pages, entry_top): (Vec<Page>, Box<dyn Fn(usize) -> f32>) = if folding {
        (
            shelf.iter().map(|entry| entry.page.clone()).collect(),
            Box::new(move |index| open_entry_top(index, open_row, grid)),
        )
    } else {
        (
            rail.iter().map(|entry| entry.page.clone()).collect(),
            Box::new(move |index| index as f32 * pitch),
        )
    };
    let shared = |page: &Page| {
        shelf.iter().any(|entry| entry.page == *page)
            && rail.iter().any(|entry| entry.page == *page)
    };
    let first = pages
        .iter()
        .enumerate()
        .rposition(|(index, _)| entry_top(index) <= fallback + 1.0)
        .unwrap_or(0);
    let anchor = pages
        .iter()
        .enumerate()
        .skip(first)
        .find(|(_, page)| shared(page));
    let scroll = if let Some((index, page)) = anchor {
        FoldScroll {
            page: Some(page.clone()),
            viewport_y: entry_top(index) - fallback,
            fallback,
        }
    } else {
        FoldScroll {
            page: None,
            viewport_y: 0.0,
            fallback,
        }
    };
    remember_fold_scroll(ui, scroll);
    ui.data_mut(|data| data.insert_temp(id, true));
}

fn fold_anchor_offset(
    scroll: &FoldScroll,
    items: &[FoldItem],
    fold: f32,
    open_row: f32,
    grid: Option<GridLayout>,
    pitch: f32,
) -> f32 {
    let Some(page) = scroll.page.as_ref() else {
        return scroll.fallback;
    };
    let Some(item) = items.iter().find(|item| item.page == *page) else {
        return scroll.fallback;
    };
    let open_top = item
        .open_index
        .map(|index| open_entry_top(index, open_row, grid));
    let rail_top = item.rail_index.map(|index| index as f32 * pitch);
    let entry_top = match (open_top, rail_top) {
        (Some(open), Some(rail)) => lerp(open, rail, fold),
        (Some(open), None) => open,
        (None, Some(rail)) => rail,
        (None, None) => return scroll.fallback,
    };
    anchored_offset(entry_top, scroll.viewport_y)
}

struct FoldItem {
    key: String,
    page: Page,
    name: String,
    image: Option<String>,
    grid_image: Option<String>,
    round: bool,
    liked: bool,
    folder: Option<()>,
    open_index: Option<usize>,
    rail_index: Option<usize>,
}

fn fold_items(shelf: &[Entry], rail: &[RailEntry]) -> Vec<FoldItem> {
    let mut items = Vec::new();
    for (index, entry) in shelf.iter().enumerate() {
        let rail_index = rail.iter().position(|rail| rail.page == entry.page);
        items.push(FoldItem {
            key: format!("open-{index}-{}", entry.ordering_key()),
            page: entry.page.clone(),
            name: entry.name.clone(),
            image: entry.image.clone(),
            grid_image: entry.grid_image.clone(),
            round: entry.round,
            liked: entry.liked,
            folder: entry.folder.as_ref().map(|_| ()),
            open_index: Some(index),
            rail_index,
        });
    }
    for (index, entry) in rail.iter().enumerate() {
        if shelf.iter().any(|shelf| shelf.page == entry.page) {
            continue;
        }
        items.push(FoldItem {
            key: format!("rail-{index}"),
            page: entry.page.clone(),
            name: entry.label.clone(),
            image: entry.image.clone(),
            grid_image: entry.image.clone(),
            round: entry.round,
            liked: entry.page == Page::LikedSongs,
            folder: None,
            open_index: None,
            rail_index: Some(index),
        });
    }
    items
}

#[derive(Clone, Copy)]
struct FoldStart {
    grid: bool,
    compact: bool,
    header: f32,
}

fn remember_fold_start(ui: &egui::Ui, app: &App) {
    ui.data_mut(|data| {
        data.insert_temp(
            egui::Id::unique("sidebar-fold-start"),
            FoldStart {
                grid: app.settings.sidebar_grid,
                compact: app.settings.sidebar_compact,
                header: (ui.cursor().top() - ui.max_rect().top()).max(0.0),
            },
        );
    });
}

fn fold_start(ui: &egui::Ui, app: &App) -> FoldStart {
    ui.data(|data| data.get_temp::<FoldStart>(egui::Id::unique("sidebar-fold-start")))
        .unwrap_or(FoldStart {
            grid: app.settings.sidebar_grid,
            compact: app.settings.sidebar_compact,
            header: 112.0,
        })
}

#[derive(Clone, Copy)]
struct FoldLayout {
    origin: egui::Pos2,
    open_width: f32,
    open_row: f32,
    grid: Option<GridLayout>,
    compact: bool,
    fold: f32,
}

fn open_cover_rect(layout: FoldLayout, index: usize, entry: &Entry) -> Rect {
    if let Some(grid) = layout.grid {
        let col = index % grid.columns;
        let row = index / grid.columns;
        let card = Rect::from_min_size(
            pos2(
                layout.origin.x + col as f32 * grid.card_width,
                layout.origin.y + row as f32 * grid.row_height,
            ),
            vec2(grid.card_width, grid.card_height),
        );
        return Rect::from_min_size(
            card.min + Vec2::splat(LIBRARY_ITEM_PADDING),
            Vec2::splat((grid.card_width - LIBRARY_ITEM_PADDING * 2.0).max(1.0)),
        );
    }
    let row = Rect::from_min_size(
        pos2(
            layout.origin.x,
            layout.origin.y + index as f32 * layout.open_row,
        ),
        vec2(layout.open_width, layout.open_row),
    );
    if layout.compact {
        let indent = f32::from(entry.depth) * 14.0;
        return Rect::from_center_size(
            pos2(
                row.left() + LIBRARY_ITEM_PADDING + indent + 8.0,
                row.center().y,
            ),
            Vec2::splat(1.0),
        );
    }
    if entry.folder.is_some() {
        let indent = f32::from(entry.depth) * 14.0;
        return Rect::from_center_size(
            pos2(
                row.left() + LIBRARY_ITEM_PADDING + indent + 30.0,
                row.center().y,
            ),
            Vec2::splat(20.0),
        );
    }
    let indent = f32::from(entry.depth) * 14.0;
    Rect::from_center_size(
        pos2(
            row.left() + LIBRARY_ITEM_PADDING + indent + 22.0,
            row.center().y,
        ),
        Vec2::splat(ROW_ART),
    )
}

fn paint_fold_label(
    ui: &egui::Ui,
    palette: &Palette,
    entry: &Entry,
    index: usize,
    layout: FoldLayout,
) {
    let opacity = (1.0 - layout.fold / 0.85).clamp(0.0, 1.0);
    if opacity <= 0.01 {
        return;
    }
    let color = palette.text.gamma_multiply(opacity);
    if let Some(grid) = layout.grid {
        let col = index % grid.columns;
        let row = index / grid.columns;
        let text_left = layout.origin.x + col as f32 * grid.card_width + LIBRARY_ITEM_PADDING;
        let text_width = (grid.card_width - LIBRARY_ITEM_PADDING * 2.0).max(0.0);
        let top = layout.origin.y
            + row as f32 * grid.row_height
            + LIBRARY_ITEM_PADDING
            + (grid.card_width - LIBRARY_ITEM_PADDING * 2.0)
            + 4.0;
        paint_grid_text(
            ui,
            Rect::from_min_size(pos2(text_left, top), vec2(text_width, 18.0)),
            &entry.name,
            theme::medium(13.5),
            color,
        );
        return;
    }
    let row = Rect::from_min_size(
        pos2(
            layout.origin.x,
            layout.origin.y + index as f32 * layout.open_row,
        ),
        vec2(layout.open_width, layout.open_row),
    );
    let indent = f32::from(entry.depth) * 14.0;
    let text_left = if layout.compact {
        row.left() + LIBRARY_ITEM_PADDING + indent
    } else if entry.folder.is_some() {
        row.left() + LIBRARY_ITEM_PADDING + indent + 46.0
    } else {
        row.left() + LIBRARY_ITEM_PADDING + indent + 22.0 + ROW_ART / 2.0 + 12.0
    };
    let text_right = row.right() - LIBRARY_ITEM_PADDING;
    crate::bidi::paint_line(
        ui.painter(),
        text_left,
        text_right,
        row.center().y - if layout.compact { 0.0 } else { 9.0 },
        &entry.name,
        theme::medium(if layout.compact { 13.5 } else { 14.0 }),
        color,
    );
}

fn paint_library_cover(app: &App, ui: &egui::Ui, item: &FoldItem, image: Option<&str>, rect: Rect) {
    let palette = app.palette;
    let radius = if item.round { rect.width() / 2.0 } else { 6.0 };
    if item.liked {
        liked_cover(ui, rect, radius);
    } else if item.folder.is_some() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(radius.min(127.0) as u8),
            palette.surface,
        );
        Icon::Library
            .image(palette.secondary, rect.width() * 0.4)
            .paint_at(
                ui,
                Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.4)),
            );
    } else {
        super::widgets::paint_cover(
            ui,
            &palette,
            image,
            rect,
            radius,
            if item.round { Icon::User } else { Icon::Music },
            Some(app.backend.art()),
        );
    }
}

/// The rail's create button: a plus in a grey disc, lighter under the
/// pointer.
fn rail_create_button(ui: &mut egui::Ui, palette: &Palette, label: &str) -> egui::Response {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), egui::Sense::hover());
    let rect = Rect::from_center_size(row.center(), Vec2::splat(44.0));
    let response = ui.interact(
        rect,
        egui::Id::unique("sidebar-rail-create"),
        egui::Sense::click(),
    );
    let lit = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    ui.painter().circle_filled(
        rect.center(),
        rect.width() / 2.0,
        palette.surface.lerp_to_gamma(palette.surface_hover, lit),
    );
    theme::paint_icon(
        ui,
        Icon::Plus,
        rect,
        22.0,
        palette.secondary.lerp_to_gamma(palette.text, lit),
    );
    theme::focus_ring(ui, &response);
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    response
}

/// One round navigation button in the rail.
fn rail_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    active: bool,
    label: &str,
) -> egui::Response {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), egui::Sense::hover());
    let rect = Rect::from_center_size(row.center(), Vec2::splat(40.0));
    let response = ui.interact(
        rect,
        egui::Id::unique(("sidebar-rail-button", label)),
        egui::Sense::click(),
    );
    let lit = crate::motion::fade(ui, response.id, response.hovered());
    let here = crate::motion::fade(ui, response.id.with("here"), active);
    let foreground = crate::motion::mix(palette.secondary, palette.text, lit.max(here));
    let fill = crate::motion::mix(
        palette.surface.gamma_multiply(lit),
        palette.surface_active,
        here,
    );
    ui.painter().rect_filled(rect, 10.0, fill);
    theme::paint_icon(ui, icon, rect, 22.0, foreground);
    theme::focus_ring(ui, &response);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, label)
    });
    response.on_hover_text(label)
}

fn expanded_art_rect(ui: &egui::Ui) -> Rect {
    let side = expanded_art_side(ui);
    Rect::from_min_size(
        pos2(
            ui.max_rect().left(),
            ui.max_rect().bottom() - EXPANDED_ART_GAP - side,
        ),
        Vec2::splat(side),
    )
}

fn reserve_expanded_art(ui: &mut egui::Ui, rect: Rect) {
    egui::Panel::bottom("sidebar-art-space")
        .exact_size(rect.height() + EXPANDED_ART_GAP)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new())
        .show(ui, |_| {});
}

/// In grid mode content continues behind the shared fixed artwork.
fn paint_grid_art_mask(app: &App, ui: &egui::Ui, rect: Rect) {
    let bottom_fade_rect = Rect::from_min_max(
        pos2(ui.max_rect().left(), rect.bottom() - 64.0),
        pos2(ui.max_rect().right(), rect.bottom()),
    );
    super::widgets::paint_vertical_gradient(
        ui,
        bottom_fade_rect,
        egui::Color32::TRANSPARENT,
        app.palette.panel,
    );
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(ui.max_rect().left(), rect.bottom()),
            ui.max_rect().right_bottom(),
        ),
        0.0,
        app.palette.panel,
    );
}

fn has_expanded_art(app: &App) -> bool {
    app.settings.art_expanded
        && match app.frame_now() {
            Some(now) => now.art_url.is_some() || now.art_small.is_some(),
            None => app
                .now_playing()
                .is_some_and(|now| now.art_url.is_some() || now.art_small.is_some()),
        }
}

fn expanded_art_side(ui: &egui::Ui) -> f32 {
    ui.max_rect()
        .width()
        .min(ui.max_rect().height() * 0.45)
        .max(80.0)
}

fn paint_expanded_art(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let mut now_owned = None;
    let Some(now) = app.frame_now_or_owned(&mut now_owned) else {
        return;
    };
    let Some(url) = now.art_url.clone().or_else(|| now.art_small.clone()) else {
        return;
    };
    let album_id = now.album_id.clone();
    let show_id = now.show_id.clone();
    let palette = app.palette;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 0],
            blur: 28,
            spread: 0,
            color: egui::Color32::from_black_alpha(if palette.dark { 120 } else { 40 }),
        }
        .as_shape(rect, egui::CornerRadius::same(8)),
    );
    super::widgets::playing_cover(
        ui,
        &palette,
        app.backend.art(),
        "sidebar-art",
        Some(&url),
        rect,
        8.0,
    );
    let art = ui.interact(rect, egui::Id::unique("sidebar-art"), Sense::click());
    let chevron_rect = Rect::from_center_size(
        pos2(rect.right() - 16.0, rect.top() + 16.0),
        Vec2::splat(20.0),
    );
    let over_chevron = ui.rect_contains_pointer(chevron_rect);
    let chevron_id = egui::Id::unique("sidebar-art-collapse");
    // Focus keeps the button up once Tab has reached it.
    let chevron_focused = ui.memory(|memory| memory.has_focus(chevron_id));
    if art.hovered() || over_chevron || chevron_focused {
        let label = gettext(app.locale, "Shrink cover");
        let chevron = ui
            .interact(chevron_rect, chevron_id, Sense::click())
            .on_hover_text(label.as_ref());
        chevron.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label.as_ref())
        });
        ui.painter().circle_filled(
            chevron_rect.center(),
            10.0,
            palette.panel.gamma_multiply(0.9),
        );
        Icon::ChevronDown.image(palette.text, 14.0).paint_at(
            ui,
            Rect::from_center_size(chevron_rect.center(), Vec2::splat(14.0)),
        );
        theme::focus_ring(ui, &chevron);
        if chevron.clicked() {
            app.settings.art_expanded = false;
            app.actions.push(Action::SettingsChanged);
        }
    }
    if art.clicked() && !over_chevron {
        if let Some(id) = album_id {
            app.actions.push(Action::Open(Page::Album(id)));
        } else if let Some(id) = show_id {
            app.actions.push(Action::Open(Page::Show(id)));
        }
    }
}

/// Project the playlist shelf without changing its saved order or pins.
/// The Spotify order keeps the folder tree; ownership filtering then hides
/// playlists the account does not own and folders left empty, with counts
/// reflecting the visible rows. Text search stays flat so matches in
/// collapsed folders remain reachable. Liked Songs belongs to the account.
fn playlist_rows(app: &App, sort: LibrarySort, needle: &str, entries: &mut Vec<Entry>) {
    let liked = liked_entry(app);
    if needle.is_empty() || liked.name.to_lowercase().contains(needle) {
        entries.push(liked);
    }
    let user_id = app.user_id().filter(|id| !id.is_empty());
    // Name keeps playlists inside their folders, as Spotify does, and sorts
    // each folder on its own (#651).
    let folders = match sort {
        LibrarySort::Spotify => true,
        LibrarySort::Name => app
            .rootlist
            .iter()
            .any(|row| matches!(row, crate::player::RootlistEntry::FolderStart { .. })),
        _ => false,
    };
    if folders && needle.is_empty() {
        folder_rows(app, user_id.unwrap_or(""), entries);
    } else if let Some(playlists) = app.library.playlists.get() {
        for (index, playlist) in playlists.iter().enumerate() {
            if app.settings.library_by_you && !user_id.is_some_and(|id| playlist.owned_by(id)) {
                continue;
            }
            if !needle.is_empty() && !playlist.name.to_lowercase().contains(needle) {
                continue;
            }
            entries.push(playlist_entry(
                app.locale,
                playlist,
                index,
                user_id.unwrap_or(""),
                app.can_edit_playlist(playlist),
                0,
                EntryArt::of(app),
            ));
        }
    }
}

/// Playlist rows in account order, including collapsible folders (#95).
/// With the By You filter only owned playlists are shown; folders left
/// empty are hidden and their counts reflect the visible rows.
fn folder_rows(app: &App, user_id: &str, entries: &mut Vec<Entry>) {
    use crate::player::RootlistEntry;
    let Some(playlists) = app.library.playlists.get() else {
        return;
    };
    let by_uri: std::collections::HashMap<&str, (usize, &crate::api::models::Playlist)> = playlists
        .iter()
        .enumerate()
        .map(|(index, playlist)| (playlist.uri.as_str(), (index, playlist)))
        .collect();
    let by_you = app.settings.library_by_you;
    let owner = app.user_id().filter(|id| !id.is_empty());
    let visible = |playlist: &crate::api::models::Playlist| {
        !by_you || owner.is_some_and(|id| playlist.owned_by(id))
    };
    let mut depth = 0u8;
    // Rows inside a rolled-up folder stay off the list; the stack knows
    // how deep the rolled-up one sits.
    let mut hidden_from: Option<u8> = None;
    // Folders emptied by the ownership filter are skipped with their whole
    // subtree; the depth below remembers where the skipped folder started.
    let mut skipped_from: Option<u8> = None;
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for row in &app.rootlist {
        match row {
            RootlistEntry::FolderStart { id, name } => {
                if skipped_from.is_some() || hidden_from.is_some() {
                    depth += 1;
                    continue;
                }
                let count = if by_you {
                    folder_visible_playlists(&app.rootlist, &by_uri, &visible, id)
                } else {
                    folder_playlists(&app.rootlist, id)
                };
                if by_you && count == 0 {
                    skipped_from = Some(depth);
                    depth += 1;
                    continue;
                }
                let collapsed = app.collapsed_folders.contains(id);
                entries.push(Entry {
                    image: None,
                    grid_image: None,
                    name: if name.is_empty() {
                        gettext(app.locale, "Folder").into_owned()
                    } else {
                        name.clone()
                    },
                    subtitle: app.locale.folder_playlist_count(count as u32),
                    grid_subtitle: app.locale.playlist_count(count as u32),
                    page: Page::Home,
                    uri: String::new(),
                    round: false,
                    liked: false,
                    owned: false,
                    editable: false,
                    playlist_index: None,
                    folder: Some((id.clone(), collapsed, count)),
                    depth,
                    added_at: None,
                });
                if collapsed {
                    hidden_from = Some(depth);
                }
                depth += 1;
            }
            RootlistEntry::FolderEnd => {
                depth = depth.saturating_sub(1);
                if skipped_from == Some(depth) {
                    skipped_from = None;
                }
                if hidden_from == Some(depth) {
                    hidden_from = None;
                }
            }
            RootlistEntry::Playlist(uri) => {
                if skipped_from.is_some() {
                    continue;
                }
                let Some((index, playlist)) = by_uri.get(uri.as_str()) else {
                    continue;
                };
                if !visible(playlist) {
                    continue;
                }
                if !seen.insert(uri.as_str()) {
                    continue;
                }
                if hidden_from.is_some() && !app.settings.pinned_contexts.contains(uri) {
                    continue;
                }
                entries.push(playlist_entry(
                    app.locale,
                    playlist,
                    *index,
                    user_id,
                    app.can_edit_playlist(playlist),
                    depth,
                    EntryArt::of(app),
                ));
            }
        }
    }
    // Playlists the rootlist has not met yet, the newly followed, wait at
    // the end rather than vanish.
    for (index, playlist) in playlists.iter().enumerate() {
        if !visible(playlist) {
            continue;
        }
        if !seen.contains(playlist.uri.as_str()) {
            entries.push(playlist_entry(
                app.locale,
                playlist,
                index,
                user_id,
                app.can_edit_playlist(playlist),
                0,
                EntryArt::of(app),
            ));
        }
    }
}

/// How many playlists a folder holds that pass the ownership filter,
/// nested ones included. Counts occurrences like `folder_playlists`.
fn folder_visible_playlists(
    rootlist: &[crate::player::RootlistEntry],
    by_uri: &std::collections::HashMap<&str, (usize, &crate::api::models::Playlist)>,
    visible: &impl Fn(&crate::api::models::Playlist) -> bool,
    id: &str,
) -> usize {
    use crate::player::RootlistEntry;
    let mut counting = false;
    let mut depth = 0usize;
    let mut count = 0;
    for row in rootlist {
        match row {
            RootlistEntry::FolderStart { id: this, .. } => {
                if counting {
                    depth += 1;
                } else if this == id {
                    counting = true;
                    depth = 1;
                }
            }
            RootlistEntry::FolderEnd if counting => {
                depth -= 1;
                if depth == 0 {
                    return count;
                }
            }
            RootlistEntry::Playlist(uri)
                if counting
                    && by_uri
                        .get(uri.as_str())
                        .is_some_and(|(_, playlist)| visible(playlist)) =>
            {
                count += 1;
            }
            _ => {}
        }
    }
    count
}

/// How many playlists a folder holds, nested ones included.
fn folder_playlists(rootlist: &[crate::player::RootlistEntry], id: &str) -> usize {
    use crate::player::RootlistEntry;
    let mut counting = false;
    let mut depth = 0usize;
    let mut count = 0;
    for row in rootlist {
        match row {
            RootlistEntry::FolderStart { id: this, .. } => {
                if counting {
                    depth += 1;
                } else if this == id {
                    counting = true;
                    depth = 1;
                }
            }
            RootlistEntry::FolderEnd if counting => {
                depth -= 1;
                if depth == 0 {
                    return count;
                }
            }
            RootlistEntry::Playlist(_) if counting => count += 1,
            _ => {}
        }
    }
    count
}

/// The artwork widths a row and a grid card ask for on this display.
#[derive(Clone, Copy)]
struct EntryArt {
    row: u32,
    grid: u32,
}

impl EntryArt {
    fn of(app: &App) -> Self {
        Self {
            row: app.art_px(ROW_ART),
            grid: app.art_px(super::widgets::CARD_ART),
        }
    }
}

fn playlist_entry(
    locale: Locale,
    playlist: &crate::api::models::Playlist,
    index: usize,
    user_id: &str,
    editable: bool,
    depth: u8,
    art: EntryArt,
) -> Entry {
    Entry {
        image: pick_image(&playlist.images, art.row).map(str::to_string),
        grid_image: pick_image(&playlist.images, art.grid).map(str::to_string),
        name: playlist.name.clone(),
        // Translators: {owner} is the name of the playlist's owner.
        subtitle: gettext(locale, "Playlist • {owner}").replace("{owner}", playlist.owner_name()),
        grid_subtitle: playlist.owner_name().to_string(),
        page: Page::Playlist(playlist.id.clone()),
        uri: playlist.uri.clone(),
        round: false,
        liked: false,
        owned: playlist.owned_by(user_id),
        editable,
        playlist_index: Some(index),
        folder: None,
        depth,
        added_at: None,
    }
}

fn library_expanded(ui: &egui::Ui) -> bool {
    ui.data(|data| data.get_temp(egui::Id::unique("library-expanded")))
        .unwrap_or_default()
}

fn set_library_expanded(ui: &egui::Ui, expanded: bool) {
    ui.data_mut(|data| data.insert_temp(egui::Id::unique("library-expanded"), expanded));
}

fn library_header(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let heading = gettext(locale, "Your Library");
    let create = gettext(locale, "Create");
    let create_label = gettext(locale, "Create a playlist");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if theme::icon_button(
            ui,
            Icon::PanelLeft,
            16.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "Show covers only"),
        )
        .clicked()
        {
            app.actions.push(Action::SetSidebarRail(true));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let expanded = library_expanded(ui);
            let (icon, label) = if expanded {
                (Icon::Shrink, gettext(locale, "Restore library width"))
            } else {
                (Icon::Maximize, gettext(locale, "Expand library"))
            };
            if theme::icon_button(ui, icon, 16.0, palette.secondary, palette.text, &label).clicked()
            {
                set_library_expanded(ui, !expanded);
            }
            // Drop the Create caption before shrinking or hiding the title.
            let title_width = |ui: &egui::Ui, size| {
                ui.painter()
                    .layout_no_wrap(heading.to_string(), theme::bold(size), palette.text)
                    .size()
                    .x
            };
            // Reserve the plus and its spacing, then leave a clear gap after the heading.
            const ICON_SPACE: f32 = 24.0;
            const TITLE_GAP: f32 = 12.0;
            let with_caption = title_width(ui, 15.0)
                + theme::soft_button_width(ui, &create)
                + ICON_SPACE
                + TITLE_GAP
                <= ui.available_width();
            let response = if with_caption {
                let button = theme::soft_button(ui, &palette, Some(Icon::Plus), &create, false);
                // The visible caption takes precedence over a fastframe button's
                // accessibility_label. Keep the full name in both layouts.
                ui.ctx().accesskit_node_builder(button.id, |node| {
                    node.set_label(create_label.as_ref())
                });
                button.on_hover_text(create_label.as_ref())
            } else {
                theme::icon_button(
                    ui,
                    Icon::Plus,
                    16.0,
                    palette.secondary,
                    palette.text,
                    &create_label,
                )
            };
            if response.clicked() {
                app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
                    name: String::new(),
                    public: false,
                    add_uris: Vec::new(),
                }));
            }
            if let Some(size) = [15.0, 14.0, 13.0]
                .into_iter()
                .find(|&size| title_width(ui, size) + TITLE_GAP <= ui.available_width())
            {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    theme::text(ui, heading, theme::bold(size), palette.text);
                });
            }
        });
    });
}

/// Keep every shelf reachable with a wheel, a keyboard or the edge buttons.
fn library_filters(app: &mut App, ui: &mut egui::Ui, filter: &mut Filter) {
    let palette = app.palette;
    let locale = app.locale;
    let id = egui::Id::unique("library-filters");
    let offset = ui.data_mut(|data| data.remove_temp::<f32>(id));
    const ARROW: f32 = 30.0;
    const GUTTER: f32 = ARROW + 8.0;
    let row = super::widgets::chip_row(ui, id, palette.panel, offset, GUTTER, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (value, label) in [
            (Filter::Playlists, gettext(locale, "Playlists")),
            (Filter::Podcasts, gettext(locale, "Podcasts")),
            (Filter::Albums, gettext(locale, "Albums")),
            (Filter::Artists, gettext(locale, "Artists")),
        ] {
            let chip = theme::soft_button(ui, &palette, None, &label, *filter == value);
            if chip.clicked() {
                *filter = value;
            }
            if chip.clicked() || chip.gained_focus() {
                chip.scroll_to_me(Some(Align::Center));
            }
        }
        if *filter == Filter::Playlists {
            // Translators: Library filter for playlists created by the signed-in user.
            let label = gettext(locale, "By You");
            let by_you = app.settings.library_by_you;
            let response = theme::soft_button(ui, &palette, None, &label, by_you);
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), by_you, &*label)
            });
            if response.gained_focus() {
                response.scroll_to_me(None);
            }
            if response.clicked() {
                app.actions.push(Action::SetLibraryByYou(!by_you));
            }
        }
    });
    let x = row.state.clamped_offset().x;
    let max = row.content_size.x - row.inner_rect.width();
    let step = (row.inner_rect.width() - 2.0 * GUTTER).max(ARROW);
    for (visible, icon, label, left, target) in [
        (
            x > 0.5,
            Icon::ChevronLeft,
            gettext(locale, "Previous filters"),
            row.inner_rect.left(),
            x - step,
        ),
        (
            max - x > 0.5,
            Icon::ChevronRight,
            gettext(locale, "More filters"),
            row.inner_rect.right() - ARROW,
            x + step,
        ),
    ] {
        if visible {
            let rect = Rect::from_min_size(
                pos2(left, row.inner_rect.top()),
                vec2(ARROW, row.content_size.y),
            );
            ui.painter()
                .circle_filled(rect.center(), ARROW / 2.0, palette.surface);
            if theme::icon_button_at(
                ui,
                id.with(label.as_ref()),
                rect,
                icon,
                17.0,
                palette.secondary,
                palette.text,
                false,
                &label,
            )
            .clicked()
            {
                ui.data_mut(|data| data.insert_temp(id, target.clamp(0.0, max.max(0.0))));
                ui.ctx().request_repaint();
            }
        }
    }
}

/// Library heading, shelf filters, sort and search. Returns the shelf now shown.
fn library_chrome(app: &mut App, ui: &mut egui::Ui) -> Filter {
    let palette = app.palette;
    let locale = app.locale;
    // Home and Search live in the top bar, beside the search field, so the
    // Library starts at the top of the sidebar.
    ui.add_space(4.0);

    let filter_id = egui::Id::unique("sidebar-filter");
    let mut filter = ui
        .data(|data| data.get_temp::<Filter>(filter_id))
        .unwrap_or_default();
    let show_search_id = egui::Id::unique("sidebar-show-search");
    let mut show_search = ui
        .data(|data| data.get_temp::<bool>(show_search_id))
        .unwrap_or(false);

    let mut focus_search = false;

    library_header(app, ui);
    ui.add_space(10.0);
    library_filters(app, ui, &mut filter);
    let sort = selected_sort(app, filter);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        if theme::icon_button(
            ui,
            Icon::Search,
            17.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "Search Your Library"),
        )
        .clicked()
        {
            show_search = !show_search;
            if show_search {
                focus_search = true;
            } else {
                app.library.filter.clear();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let grid = app.settings.sidebar_grid;
            let (icon, label) = if grid {
                (Icon::LayoutGrid, gettext(locale, "Show as list"))
            } else {
                (Icon::LayoutList, gettext(locale, "Show as grid"))
            };
            if theme::icon_button(ui, icon, 16.0, palette.secondary, palette.text, &label).clicked()
            {
                app.actions.push(Action::SetLibraryGrid(!grid));
            }
            sort_menu(app, ui, filter, sort);
        });
    });
    ui.data_mut(|data| {
        data.insert_temp(filter_id, filter);
        data.insert_temp(show_search_id, show_search);
    });
    if show_search {
        ui.add_space(4.0);
        let response = super::widgets::search_field(
            ui,
            &palette,
            app.locale,
            egui::Id::unique("sidebar-search"),
            &mut app.library.filter,
            &gettext(locale, "Search in Your Library"),
            ui.available_width() - 4.0,
        );
        if focus_search {
            response.request_focus();
        }
    }
    ui.add_space(6.0);
    filter
}

/// Load and project the current shelf. Playlist ownership and text filters
/// are applied before ordering and pin placement.
fn collect_library(app: &mut App, filter: Filter) -> LibraryShelf {
    let locale = app.locale;
    let sort = selected_sort(app, filter);
    match filter {
        Filter::Playlists => {}
        Filter::Albums => {
            if !app.library.albums.loading
                && app.library.albums.error.is_none()
                && (!app.library.albums.loaded_once
                    || (sort != LibrarySort::Library && app.library.albums.can_load_more()))
            {
                app.actions.push(Action::LoadMore(Page::Albums));
            }
        }
        Filter::Artists => {
            if !app.library.artists.loading
                && app.library.artists.error.is_none()
                && (!app.library.artists.loaded_once
                    || (sort != LibrarySort::Library && app.library.artists.can_load_more()))
            {
                app.actions.push(Action::LoadMore(Page::Artists));
            }
        }
        Filter::Podcasts => {
            if !app.library.shows.loading
                && app.library.shows.error.is_none()
                && (!app.library.shows.loaded_once
                    || (sort != LibrarySort::Library && app.library.shows.can_load_more()))
            {
                app.actions.push(Action::LoadMore(Page::Podcasts));
            }
        }
    }

    let needle = app.library.filter.trim().to_lowercase();
    let mut entries: Vec<Entry> = Vec::new();
    let art = EntryArt::of(app);
    let mut loading = false;
    let mut error: Option<String> = None;
    let mut more_page: Option<Page> = None;
    // Only this order looks at the dates, and reading one is slow enough to
    // notice for every row of a large Library on every frame.
    let dated = sort == LibrarySort::RecentlyAdded;
    let added_at = |value: Option<&str>| if dated { saved_time(value) } else { None };
    match filter {
        Filter::Playlists => {
            playlist_rows(app, sort, &needle, &mut entries);
            match &app.library.playlists {
                Loadable::Loaded(_) => {}
                Loadable::Loading | Loadable::NotLoaded => loading = true,
                Loadable::Failed(message) => error = Some(message.clone()),
            }
        }
        Filter::Albums => {
            for saved in &app.library.albums.items {
                let album = &saved.album;
                if !needle.is_empty()
                    && !album.name.to_lowercase().contains(&needle)
                    && !album
                        .artists
                        .iter()
                        .any(|a| a.name.to_lowercase().contains(&needle))
                {
                    continue;
                }
                let artists = crate::api::models::join_names(
                    album.artists.iter().map(|artist| artist.name.as_str()),
                );
                entries.push(Entry {
                    image: pick_image(&album.images, art.row).map(str::to_string),
                    grid_image: pick_image(&album.images, art.grid).map(str::to_string),
                    name: album.name.clone(),
                    subtitle: format!("{} • {artists}", app.album_kind_label(album)),
                    grid_subtitle: artists,
                    page: Page::Album(album.id.clone()),
                    uri: album.uri.clone(),
                    round: false,
                    liked: false,
                    owned: false,
                    editable: false,
                    playlist_index: None,
                    folder: None,
                    depth: 0,
                    added_at: added_at(saved.added_at.as_deref()),
                });
            }
            loading = app.library.albums.loading && app.library.albums.items.is_empty();
            error = app.library.albums.error.clone();
            if app.library.albums.error.is_none() && app.library.albums.can_load_more() {
                more_page = Some(Page::Albums);
            }
        }
        Filter::Artists => {
            for artist in &app.library.artists.items {
                if !needle.is_empty() && !artist.name.to_lowercase().contains(&needle) {
                    continue;
                }
                entries.push(Entry {
                    image: pick_image(&artist.images, art.row).map(str::to_string),
                    grid_image: pick_image(&artist.images, art.grid).map(str::to_string),
                    name: artist.name.clone(),
                    subtitle: gettext(locale, "Artist").into_owned(),
                    grid_subtitle: String::new(),
                    page: Page::Artist(artist.id.clone()),
                    uri: artist.uri.clone(),
                    round: true,
                    liked: false,
                    owned: false,
                    editable: false,
                    playlist_index: None,
                    folder: None,
                    depth: 0,
                    added_at: None,
                });
            }
            loading = app.library.artists.loading && app.library.artists.items.is_empty();
            error = app.library.artists.error.clone();
            if app.library.artists.error.is_none() && app.library.artists.can_load_more() {
                more_page = Some(Page::Artists);
            }
        }
        Filter::Podcasts => {
            for saved in &app.library.shows.items {
                let show = &saved.show;
                // Audiobooks arrive as shows, but librespot can't play them.
                if app.audiobook_shows.contains(&show.uri) {
                    continue;
                }
                if !needle.is_empty() && !show.name.to_lowercase().contains(&needle) {
                    continue;
                }
                entries.push(Entry {
                    image: pick_image(&show.images, art.row).map(str::to_string),
                    grid_image: pick_image(&show.images, art.grid).map(str::to_string),
                    name: show.name.clone(),
                    // Translators: {publisher} is the podcast's publisher.
                    subtitle: gettext(locale, "Podcast • {publisher}")
                        .replace("{publisher}", &show.publisher),
                    grid_subtitle: show.publisher.clone(),
                    page: Page::Show(show.id.clone()),
                    uri: show.uri.clone(),
                    round: false,
                    liked: false,
                    owned: false,
                    editable: false,
                    playlist_index: None,
                    folder: None,
                    depth: 0,
                    added_at: added_at(saved.added_at.as_deref()),
                });
            }
            loading = app.library.shows.loading && app.library.shows.items.is_empty();
            error = app.library.shows.error.clone();
            if app.library.shows.error.is_none() && app.library.shows.can_load_more() {
                more_page = Some(Page::Podcasts);
            }
        }
    }

    order_entries(app, filter, sort, &mut entries);
    LibraryShelf {
        entries,
        loading,
        error,
        more_page,
    }
}

/// What an empty shelf says, in the words of its full page. The lines wrap,
/// since the sidebar can be narrower than they are.
fn empty_shelf(ui: &mut egui::Ui, palette: &Palette, locale: Locale, filter: Filter) {
    let page = match filter {
        Filter::Playlists => None,
        Filter::Albums => Some(Page::Albums),
        Filter::Artists => Some(Page::Artists),
        Filter::Podcasts => Some(Page::Podcasts),
    };
    let lines = match page {
        Some(page) => {
            let (title, body) = super::library::empty_lines(locale, &page);
            vec![title, body]
        }
        None => vec![gettext(locale, "Nothing here yet.")],
    };
    for line in lines {
        ui.add(
            egui::Label::new(
                egui::RichText::new(line)
                    .font(theme::regular(13.0))
                    .color(palette.secondary),
            )
            .wrap()
            .selectable(false),
        );
    }
}

/// Draw the Library: shelf controls, its search, and the visible rows.
/// Playlist ownership and text filters are applied before ordering and pin placement.
fn contents(app: &mut App, ui: &mut egui::Ui, grid_art: Option<Rect>) {
    let palette = app.palette;
    let filter = library_chrome(app, ui);
    remember_fold_start(ui, app);

    let LibraryShelf {
        entries,
        loading,
        error,
        more_page,
    } = collect_library(app, filter);
    let sort = selected_sort(app, filter);
    let needle = app.library.filter.trim().to_lowercase();
    let custom_order = filter == Filter::Playlists && sort == LibrarySort::Local;
    let pins = app.settings.library_pins();
    let pinned_rows = entries
        .iter()
        .take_while(|entry| pins.iter().any(|key| key == entry.ordering_key()))
        .count();
    let playing_context = app.playing_context_uri().map(std::borrow::Cow::into_owned);
    let context_playing = app.believed_playing();
    let current_page = app.page().clone();

    let mut list_scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if ignore_residual_scroll(ui) {
        list_scroll = list_scroll.scroll_source(egui::scroll_area::ScrollSource {
            mouse_wheel: false,
            ..Default::default()
        });
    }
    let mut forced = None;
    if let Some(scroll) = take_fold_scroll(ui) {
        let pages: Vec<_> = entries.iter().map(|entry| entry.page.clone()).collect();
        let grid = app
            .settings
            .sidebar_grid
            .then(|| grid_layout(ui.available_width()));
        let row_height = if app.settings.sidebar_compact {
            COMPACT_ROW_HEIGHT
        } else {
            DEFAULT_ROW_HEIGHT
        };
        let offset = destination_scroll_offset(&scroll, &pages, |index| {
            open_entry_top(index, row_height, grid)
        });
        forced = Some(offset);
        list_scroll = list_scroll.vertical_scroll_offset(offset);
    }
    let painted = painted_scroll_offset(ui, "sidebar-list", forced);
    crate::autoscroll::show(
        ui,
        "sidebar-list",
        list_scroll,
        egui::Vec2b::new(false, true),
        |ui| {
            if egui::DragAndDrop::has_payload_of_type::<DragTrack>(ui.ctx())
                || egui::DragAndDrop::has_payload_of_type::<DragAlbum>(ui.ctx())
                || egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx())
            {
                super::widgets::scroll_during_drag(ui);
            }
            if let Some(error) = &error {
                super::widgets::error_row(ui, app, error, None);
            }
            if entries.is_empty() && !loading && error.is_none() {
                ui.add_space(12.0);
                if needle.is_empty() {
                    empty_shelf(ui, &palette, app.locale, filter);
                } else {
                    theme::subtle(ui, &palette, &gettext(app.locale, "No matches."));
                }
            }
            if app.settings.sidebar_grid {
                let origin = ui.cursor().min;
                library_grid(
                    app,
                    ui,
                    &entries,
                    filter,
                    custom_order,
                    pinned_rows,
                    grid_art,
                );
                if loading {
                    awaited_grid(app, ui, origin, entries.len(), filter == Filter::Artists);
                }
                if let Some(page) = more_page {
                    super::widgets::load_more_when_near_end(ui, app, page, true);
                }
                ui.add_space(grid_art.map_or(0.0, |rect| ui.max_rect().bottom() - rect.top()));
                return;
            }

            let compact = app.settings.sidebar_compact;
            let row_height = if compact {
                COMPACT_ROW_HEIGHT
            } else {
                DEFAULT_ROW_HEIGHT
            };
            // Calculate drop positions from fixed row height because rows shift
            // before drawing.
            let list_top = ui.cursor().top();
            let pointer = ui.ctx().pointer_latest_pos().filter(|pos| {
                ui.clip_rect().contains(*pos) && ui.rect_contains_pointer(ui.clip_rect())
            });
            let dragging_addition = dragging_playlist_add(ui.ctx());
            let drop_target = dragging_addition
                .then_some(pointer)
                .flatten()
                .map(|pos| ((pos.y - list_top) / row_height).floor())
                .filter(|row| *row >= 0.0 && *row < entries.len() as f32)
                .map(|row| row as usize)
                .filter(|row| accepts_playlist_add_drop(ui.ctx(), &entries[*row]));
            // Sidebar entries, including Liked Songs, drop between rows.
            let reordering = egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx());
            let reorder_slot = reordering.then_some(pointer).flatten().map(|pos| {
                (((pos.y - list_top) / row_height).round().max(0.0) as usize).min(entries.len())
            });
            let art = app.backend.art().clone();
            super::widgets::virtual_rows(ui, entries.len(), row_height, |ui, index| {
                let entry = &entries[index];
                if !app.settings.sidebar_compact
                    && let Some(image) = &entry.image
                {
                    // Prepare the enlarged preview before this row is opened.
                    app.softened_covers.texture(ui.ctx(), &art, image);
                }
                let droppable = accepts_playlist_add_drop(ui.ctx(), entry);
                let drop_hover = drop_target == Some(index);
                let active = entry.folder.is_none() && entry.page == current_page;
                // Liked Songs has no URI of its own here; Spotify plays it
                // as the account's collection context.
                let current = entry_is_playing_context(entry, playing_context.as_deref());
                let playing = context_playing && current;
                let pinned = pins.iter().any(|key| key == entry.ordering_key());
                let (_, rect) = ui.allocate_space(vec2(ui.available_width(), row_height));
                let id = ui.scope_id().with((
                    "library-row",
                    &entry.uri,
                    entry.liked,
                    entry.folder.as_ref().map(|(id, _, _)| id),
                ));
                let response = ui.interact(rect, id, Sense::click_and_drag());
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::Button,
                        ui.is_enabled(),
                        active,
                        if let Some((_, collapsed, _)) = &entry.folder {
                            app.locale.folder_state_label(&entry.name, *collapsed)
                        } else {
                            entry.name.clone()
                        },
                    )
                });
                theme::focus_ring(ui, &response);
                // Animate rows around the current track or entry drop target.
                let shift = ui.ctx().animate_value_with_time(
                    ui.scope_id().with(("drop-shift", index)),
                    if let Some(slot) = reorder_slot {
                        if index < slot { -4.0 } else { 4.0 }
                    } else {
                        match drop_target {
                            Some(target) if index < target => -4.0,
                            Some(target) if index > target => 4.0,
                            _ => 0.0,
                        }
                    },
                    crate::motion::seconds(ui.ctx(), 0.12),
                );
                let rect = rect.translate(vec2(0.0, shift));
                // Set when the cover play button takes a click, so a double
                // click on it does not also play from the row.
                let mut cover_took_click = false;
                if ui.is_rect_visible(rect) {
                    if active {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(6), palette.surface);
                    } else {
                        let lit = crate::motion::fade(ui, response.id, response.hovered());
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.surface_hover.gamma_multiply(0.6 * lit),
                        );
                    }
                    if drop_hover {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.accent.gamma_multiply(0.18),
                        );
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(6),
                            egui::Stroke::new(1.5, palette.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let name_color = if playing {
                        palette.accent
                    } else {
                        palette.text
                    };
                    let indent = f32::from(entry.depth) * 14.0;
                    if let Some((_, collapsed, _)) = &entry.folder {
                        let chevron = if *collapsed {
                            Icon::ChevronRight
                        } else {
                            Icon::ChevronDown
                        };
                        let left = rect.left() + LIBRARY_ITEM_PADDING + indent;
                        chevron.image(palette.secondary, 16.0).paint_at(
                            ui,
                            Rect::from_center_size(
                                pos2(left + 8.0, rect.center().y),
                                Vec2::splat(16.0),
                            ),
                        );
                        Icon::Library.image(palette.secondary, 20.0).paint_at(
                            ui,
                            Rect::from_center_size(
                                pos2(left + 30.0, rect.center().y),
                                Vec2::splat(20.0),
                            ),
                        );
                        let text_left = left + 46.0;
                        let text_right = rect.right() - LIBRARY_ITEM_PADDING;
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y - if compact { 0.0 } else { 9.0 },
                            &entry.name,
                            theme::medium(if compact { 13.5 } else { 14.0 }),
                            name_color,
                        );
                        if !compact {
                            crate::bidi::paint_line(
                                &painter,
                                text_left,
                                text_right,
                                rect.center().y + 10.0,
                                &entry.subtitle,
                                theme::regular(12.5),
                                palette.secondary,
                            );
                        }
                    } else if compact {
                        let text_left = rect.left() + LIBRARY_ITEM_PADDING + indent;
                        let text_right = rect.right()
                            - if playing || pinned {
                                28.0
                            } else {
                                LIBRARY_ITEM_PADDING
                            };
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y,
                            &entry.name,
                            theme::medium(13.5),
                            name_color,
                        );
                    } else {
                        let cover_rect = Rect::from_center_size(
                            pos2(
                                rect.left() + LIBRARY_ITEM_PADDING + indent + 22.0,
                                rect.center().y,
                            ),
                            Vec2::splat(ROW_ART),
                        );
                        if entry.liked {
                            liked_cover(ui, cover_rect, 6.0);
                        } else {
                            super::widgets::paint_cover(
                                ui,
                                &palette,
                                entry.image.as_deref(),
                                cover_rect,
                                if entry.round { 22.0 } else { 6.0 },
                                if entry.round { Icon::User } else { Icon::Music },
                                Some(app.backend.art()),
                            );
                        }
                        let text_left = cover_rect.right() + 12.0;
                        let text_right =
                            rect.right() - if playing { 28.0 } else { LIBRARY_ITEM_PADDING };
                        let painter = ui.painter().with_clip_rect(Rect::from_min_max(
                            pos2(text_left, rect.top()),
                            pos2(text_right, rect.bottom()),
                        ));
                        crate::bidi::paint_line(
                            &painter,
                            text_left,
                            text_right,
                            rect.center().y - 9.0,
                            &entry.name,
                            theme::medium(14.0),
                            name_color,
                        );
                        let mut subtitle_left = text_left;
                        if pinned {
                            let pin = Rect::from_center_size(
                                pos2(text_left + 6.5, rect.center().y + 10.0),
                                Vec2::splat(13.0),
                            );
                            Icon::Pin.image(palette.accent, 13.0).paint_at(ui, pin);
                            subtitle_left += 16.0;
                        }
                        crate::bidi::paint_line(
                            &painter,
                            subtitle_left,
                            text_right,
                            rect.center().y + 10.0,
                            &entry.subtitle,
                            theme::regular(12.5),
                            palette.secondary,
                        );
                        // Hovering the art offers to play right from here.
                        cover_took_click = cover_play_button(
                            app, ui, entry, index, cover_rect, &response, current,
                        );
                    }
                    if playing {
                        let icon_rect = Rect::from_center_size(
                            pos2(rect.right() - 16.0, rect.center().y),
                            Vec2::splat(16.0),
                        );
                        Icon::Volume2
                            .image(palette.accent, 16.0)
                            .paint_at(ui, icon_rect);
                    } else if compact && pinned {
                        let icon_rect = Rect::from_center_size(
                            pos2(rect.right() - 16.0, rect.center().y),
                            Vec2::splat(13.0),
                        );
                        Icon::Pin
                            .image(palette.accent, 13.0)
                            .paint_at(ui, icon_rect);
                    }
                    // Rows that cannot accept a song or album step back a little.
                    if dragging_addition && !droppable {
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(6),
                            palette.panel.gamma_multiply(0.5),
                        );
                    }
                }
                finish_entry_interaction(
                    app,
                    ui,
                    &response,
                    entry,
                    cover_took_click,
                    custom_order,
                    true,
                );
            });
            if loading {
                awaited_rows(app, ui, filter == Filter::Artists);
            }
            if let Some(slot) = reorder_slot {
                // A line in the gap the rows opened, so the eye lands
                // where the row will.
                let y = list_top + slot as f32 * row_height;
                ui.painter().hline(
                    ui.max_rect().x_range().shrink(6.0),
                    y,
                    egui::Stroke::new(2.0, palette.accent),
                );
                if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
                    && let Some(drag) = egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx())
                {
                    if filter == Filter::Playlists {
                        drop_playlist_row(app, &entries, pinned_rows, slot, &drag.uri);
                    } else {
                        drop_row(app, &entries, pinned_rows, slot, &drag.uri);
                    }
                }
            }
            if let Some(page) = more_page {
                super::widgets::load_more_when_near_end(ui, app, page, true);
            }
        },
    );
    remember_view_offset(ui, "sidebar-list", painted);
}

/// The Library's rows still to come, under the ones it has already: Liked
/// Songs needs no answer from Spotify.
fn awaited_rows(app: &App, ui: &mut egui::Ui, round: bool) {
    let compact = app.settings.sidebar_compact;
    let row_height = if compact {
        COMPACT_ROW_HEIGHT
    } else {
        DEFAULT_ROW_HEIGHT
    };
    let room = ui.clip_rect().bottom() - ui.cursor().top();
    let count = ((room / row_height) as usize).clamp(3, 20);
    let response = super::widgets::skeleton_list(
        ui,
        &app.palette,
        count,
        row_height,
        0.0,
        |skeleton, painter, index, rect| {
            let share = |line| super::widgets::skeleton_share(index, line);
            let middle = rect.center().y;
            let right = rect.right() - LIBRARY_ITEM_PADDING;
            let mut left = rect.left() + LIBRARY_ITEM_PADDING;
            if compact {
                let room = (right - left).max(0.0);
                skeleton.line(painter, left, middle, room * share(0), 9.0);
                return;
            }
            let cover =
                Rect::from_min_size(pos2(left, middle - ROW_ART / 2.0), Vec2::splat(ROW_ART));
            skeleton.bar(painter, cover, if round { ROW_ART / 2.0 } else { 6.0 });
            left = cover.right() + 12.0;
            let room = (right - left).max(0.0);
            skeleton.line(painter, left, middle - 9.0, room * share(0), 10.0);
            skeleton.line(painter, left, middle + 10.0, room * share(1), 8.0);
        },
    );
    super::widgets::loading_label(&response, app.locale);
}

/// The Library grid's cards still to come, after the `shown` ones it has
/// already, in the grid that starts at `origin`.
fn awaited_grid(app: &App, ui: &mut egui::Ui, origin: egui::Pos2, shown: usize, round: bool) {
    let layout = grid_layout(ui.available_width());
    // The rest of the last row with a card in it, and the rows after it.
    let used = shown.div_ceil(layout.columns);
    let room = ui.clip_rect().bottom() - origin.y;
    let rows = ((room / layout.row_height) as usize).clamp(used + 2, used + 8);
    let bottom = origin.y + rows as f32 * layout.row_height;
    let size = vec2(
        ui.available_width(),
        (bottom - ui.cursor().top()).max(layout.row_height),
    );
    let (rest, response) = ui.allocate_exact_size(size, Sense::hover());
    super::widgets::loading_label(&response, app.locale);
    if !ui.is_rect_visible(rest) {
        return;
    }
    let skeleton = super::widgets::Skeleton::of(ui, &app.palette);
    let painter = ui.painter();
    for index in shown..rows * layout.columns {
        let card = origin
            + vec2(
                (index % layout.columns) as f32 * layout.card_width,
                (index / layout.columns) as f32 * layout.row_height,
            );
        let side = (layout.card_width - LIBRARY_ITEM_PADDING * 2.0).max(0.0);
        let cover =
            Rect::from_min_size(card + Vec2::splat(LIBRARY_ITEM_PADDING), Vec2::splat(side));
        skeleton.bar(painter, cover, if round { side / 2.0 } else { 6.0 });
        let share = |line| super::widgets::skeleton_share(index, line);
        let (left, top) = (cover.left(), cover.bottom());
        skeleton.line(painter, left, top + 13.0, side * share(0), 9.0);
        // An artist's card has a name only.
        if !round {
            skeleton.line(painter, left, top + 31.5, side * share(1), 8.0);
        }
    }
}

const EXPANDED_ART_GAP: f32 = 10.0;
const LIBRARY_ITEM_PADDING: f32 = 8.0;
/// The cover of a list row.
const ROW_ART: f32 = 44.0;
const GRID_MIN_CARD_WIDTH: f32 = 108.0;
const GRID_MAX_COLUMNS: usize = 4;
const GRID_TEXT_HEIGHT: f32 = 44.0;

#[derive(Clone, Copy)]
struct GridLayout {
    columns: usize,
    card_width: f32,
    card_height: f32,
    row_height: f32,
}

fn grid_layout(width: f32) -> GridLayout {
    let columns = ((width / GRID_MIN_CARD_WIDTH).floor() as usize).clamp(2, GRID_MAX_COLUMNS);
    let card_width = (width / columns as f32).max(1.0);
    let card_height = card_width + GRID_TEXT_HEIGHT;
    GridLayout {
        columns,
        card_width,
        card_height,
        row_height: card_height,
    }
}

fn paint_grid_text(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
) {
    let galley = crate::bidi::layout(
        ui.painter(),
        text,
        font,
        color,
        rect.width(),
        1,
        Some(crate::bidi::ELLIPSIS),
    );
    ui.painter()
        .galley(crate::bidi::galley_pos(rect, &galley), galley, color);
}

fn grid_reorder_slot(
    pointer: egui::Pos2,
    origin: egui::Pos2,
    layout: GridLayout,
    count: usize,
) -> usize {
    let row = ((pointer.y - origin.y) / layout.row_height)
        .floor()
        .max(0.0) as usize;
    let column = ((pointer.x - origin.x) / layout.card_width)
        .floor()
        .max(0.0)
        .min((layout.columns - 1) as f32) as usize;
    let after = pointer.x - origin.x - column as f32 * layout.card_width > layout.card_width / 2.0;
    (row * layout.columns + column + usize::from(after)).min(count)
}

fn library_grid(
    app: &mut App,
    ui: &mut egui::Ui,
    entries: &[Entry],
    filter: Filter,
    custom_order: bool,
    pinned_rows: usize,
    grid_art: Option<Rect>,
) {
    if entries.is_empty() {
        return;
    }
    let palette = app.palette;
    let pins = app.settings.library_pins();
    let playing_context = app.playing_context_uri().map(std::borrow::Cow::into_owned);
    let context_playing = app.believed_playing();
    let current_page = app.page().clone();
    let layout = grid_layout(ui.available_width());
    let origin = ui.cursor().min;
    let pointer = ui.ctx().pointer_latest_pos().filter(|pos| {
        ui.clip_rect().contains(*pos)
            && ui.rect_contains_pointer(ui.clip_rect())
            && !grid_art.is_some_and(|art| art.contains(*pos))
    });
    let dragging_addition = dragging_playlist_add(ui.ctx());
    let reordering = egui::DragAndDrop::has_payload_of_type::<DragEntry>(ui.ctx());
    let reorder_slot = reordering
        .then_some(pointer)
        .flatten()
        .map(|pointer| grid_reorder_slot(pointer, origin, layout, entries.len()));
    let row_count = entries.len().div_ceil(layout.columns);
    let grid_id = ui.unique_id().with("library-grid");

    super::widgets::virtual_rows(ui, row_count, layout.row_height, |ui, row| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let start = row * layout.columns;
            let end = (start + layout.columns).min(entries.len());
            for index in start..end {
                let entry = &entries[index];
                let entry_id = (
                    entry.ordering_key(),
                    entry.liked,
                    entry.folder.as_ref().map(|(id, _, _)| id.as_str()),
                );
                ui.scope_builder(
                    egui::UiBuilder::new().scope_id(grid_id.with(entry_id)),
                    |ui| {
                        let active = entry.folder.is_none() && entry.page == current_page;
                        let playing_here =
                            entry_is_playing_context(entry, playing_context.as_deref());
                        let playing = context_playing && playing_here;
                        let pinned = pins.iter().any(|key| key == entry.ordering_key());
                        let droppable = accepts_playlist_add_drop(ui.ctx(), entry);
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(layout.card_width, layout.card_height),
                            Sense::click_and_drag(),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::Button,
                                ui.is_enabled(),
                                active,
                                if let Some((_, collapsed, _)) = &entry.folder {
                                    app.locale.folder_state_label(&entry.name, *collapsed)
                                } else {
                                    entry.name.clone()
                                },
                            )
                        });
                        theme::focus_ring(ui, &response);
                        let cover_rect = Rect::from_min_size(
                            rect.min + Vec2::splat(LIBRARY_ITEM_PADDING),
                            Vec2::splat(layout.card_width - LIBRARY_ITEM_PADDING * 2.0),
                        );
                        let mut cover_took_click = false;
                        if ui.is_rect_visible(rect) {
                            if active {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    palette.surface,
                                );
                            } else {
                                let lit = crate::motion::fade(ui, response.id, response.hovered());
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    palette.surface_hover.gamma_multiply(0.6 * lit),
                                );
                            }
                            if entry.liked {
                                liked_cover(ui, cover_rect, 6.0);
                            } else if entry.folder.is_some() {
                                ui.painter().rect_filled(
                                    cover_rect,
                                    CornerRadius::same(6),
                                    palette.surface,
                                );
                                Icon::Library
                                    .image(palette.secondary, layout.card_width * 0.3)
                                    .paint_at(
                                        ui,
                                        Rect::from_center_size(
                                            cover_rect.center(),
                                            Vec2::splat(layout.card_width * 0.3),
                                        ),
                                    );
                            } else {
                                super::widgets::paint_cover(
                                    ui,
                                    &palette,
                                    entry.grid_image.as_deref().or(entry.image.as_deref()),
                                    cover_rect,
                                    if entry.round {
                                        layout.card_width / 2.0
                                    } else {
                                        6.0
                                    },
                                    if entry.round { Icon::User } else { Icon::Music },
                                    Some(app.backend.art()),
                                );
                            }

                            cover_took_click = grid_play_button(
                                app,
                                ui,
                                entry,
                                cover_rect,
                                &response,
                                playing_here,
                            );

                            let text_left = rect.left() + LIBRARY_ITEM_PADDING;
                            let text_width = (rect.width() - LIBRARY_ITEM_PADDING * 2.0).max(0.0);
                            paint_grid_text(
                                ui,
                                Rect::from_min_size(
                                    pos2(text_left, cover_rect.bottom() + 4.0),
                                    vec2(text_width, 18.0),
                                ),
                                &entry.name,
                                theme::medium(13.5),
                                if playing {
                                    palette.accent
                                } else {
                                    palette.text
                                },
                            );
                            paint_grid_text(
                                ui,
                                Rect::from_min_size(
                                    pos2(text_left, cover_rect.bottom() + 23.0),
                                    vec2(text_width, 17.0),
                                ),
                                &entry.grid_subtitle,
                                theme::regular(12.0),
                                palette.secondary,
                            );

                            if pinned {
                                let pin_rect = grid_pin_rect(cover_rect);
                                ui.painter().circle_filled(
                                    pin_rect.center(),
                                    pin_rect.width() / 2.0,
                                    egui::Color32::from_black_alpha(170),
                                );
                                Icon::Pin.image(egui::Color32::WHITE, 12.0).paint_at(
                                    ui,
                                    Rect::from_center_size(pin_rect.center(), Vec2::splat(12.0)),
                                );
                            }
                            if dragging_addition && !droppable {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(6),
                                    palette.panel.gamma_multiply(0.5),
                                );
                            } else if dragging_addition
                                && droppable
                                && pointer.is_some_and(|pos| rect.contains(pos))
                            {
                                ui.painter().rect_stroke(
                                    cover_rect,
                                    CornerRadius::same(6),
                                    egui::Stroke::new(2.0, palette.accent),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if reorder_slot == Some(index) {
                                ui.painter().vline(
                                    rect.left(),
                                    rect.y_range(),
                                    egui::Stroke::new(2.0, palette.accent),
                                );
                            }
                            if index + 1 == entries.len() && reorder_slot == Some(entries.len()) {
                                ui.painter().vline(
                                    rect.right(),
                                    rect.y_range(),
                                    egui::Stroke::new(2.0, palette.accent),
                                );
                            }
                        }

                        finish_entry_interaction(
                            app,
                            ui,
                            &response,
                            entry,
                            cover_took_click,
                            custom_order,
                            pointer.is_some(),
                        );
                    },
                );
            }
        });
    });

    if let Some(slot) = reorder_slot
        && ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary))
        && let Some(drag) = egui::DragAndDrop::take_payload::<DragEntry>(ui.ctx())
    {
        if filter == Filter::Playlists {
            drop_playlist_row(app, entries, pinned_rows, slot, &drag.uri);
        } else {
            drop_row(app, entries, pinned_rows, slot, &drag.uri);
        }
    }
}

fn entry_menu(app: &mut App, response: &egui::Response, entry: &Entry, custom_order: bool) {
    if !entry.uri.is_empty() {
        let owned_playlist = entry
            .owned
            .then_some(entry.playlist_index)
            .flatten()
            .and_then(|index| {
                app.library
                    .playlists
                    .get()
                    .and_then(|list| list.get(index))
                    .cloned()
            });
        super::held::Menu::new().show_context(response, |ui| {
            super::widgets::context_menu_items(
                ui,
                app,
                &entry.uri,
                &entry.name,
                owned_playlist.as_ref(),
            );
            pin_menu(app, ui, entry.ordering_key());
            if custom_order
                && super::widgets::menu_item(
                    ui,
                    &app.palette,
                    Some(Icon::Clock),
                    &gettext(app.locale, "Sort by recently played"),
                )
            {
                app.actions.push(Action::SetLibrarySort {
                    shelf: Filter::Playlists,
                    sort: LibrarySort::RecentlyPlayed,
                });
            }
        });
    } else if entry.liked {
        super::held::Menu::new().show_context(response, |ui| {
            // The same width as every other menu; without it the menu
            // stretches as wide as the window.
            ui.ui().set_min_width(200.0);
            ui.ui().set_max_width(300.0);
            if super::widgets::menu_item(
                ui,
                &app.palette,
                Some(Icon::Play),
                &gettext(app.locale, "Play"),
            ) && let Some(user) = &app.user
            {
                app.actions.push(Action::PlayContext {
                    uri: crate::link::liked_songs_uri(&user.id),
                    offset_uri: None,
                    offset_index: None,
                });
            }
            pin_menu(app, ui, entry.ordering_key());
        });
    }
}

fn pin_menu(app: &mut App, ui: &mut fastframe_ui::MenuUi<'_>, key: &str) {
    let mut pins = app.settings.library_pins();
    let pinned = pins.iter().any(|held| held == key);
    let label = if pinned {
        gettext(app.locale, "Unpin")
    } else {
        gettext(app.locale, "Pin to top")
    };
    if super::widgets::menu_item(
        ui,
        &app.palette,
        Some(if pinned { Icon::PinOff } else { Icon::Pin }),
        &label,
    ) {
        if pinned {
            pins.retain(|held| held != key);
        } else {
            pins.push(key.to_string());
        }
        app.actions.push(Action::ArrangeLibrary {
            pinned: pins,
            playlist_order: None,
        });
    }
}

/// Drops within the pin block arrange pins. Below it, a drop unpins the
/// moved row and saves the full playlist arrangement at the chosen gap.
fn drop_playlist_row(app: &mut App, entries: &[Entry], pinned_rows: usize, slot: usize, key: &str) {
    if key != LIKED_SONGS_KEY
        && !app
            .library
            .playlists
            .get()
            .is_some_and(|playlists| playlists.iter().any(|playlist| playlist.uri == key))
    {
        return;
    }
    let was_pinned = app.settings.library_pins().iter().any(|held| held == key);
    if slot < pinned_rows || (was_pinned && slot == pinned_rows) {
        drop_row(app, entries, pinned_rows, slot, key);
        return;
    }
    let mut pins = app.settings.library_pins();
    pins.retain(|held| held != key);
    let mut order = full_playlist_order(app);
    let anchor = entries
        .iter()
        .skip(slot)
        .find_map(|entry| {
            if let Some((id, _, _)) = &entry.folder {
                // A drop before a collapsed folder precedes its first child
                // when switching to the flat local arrangement.
                let start = app.rootlist.iter().position(|row| matches!(row, crate::player::RootlistEntry::FolderStart { id: found, .. } if found == id))?;
                app.rootlist[start + 1..].iter().find_map(|row| match row {
                    crate::player::RootlistEntry::Playlist(held) if held != key && order.contains(held) => Some(held.as_str()),
                    _ => None,
                })
            } else {
                let held = entry.ordering_key();
                (!held.is_empty() && held != key).then_some(held)
            }
        })
        .map(str::to_string);
    order.retain(|held| held != key);
    let at = anchor
        .and_then(|anchor| order.iter().position(|held| *held == anchor))
        .unwrap_or(order.len());
    order.insert(at, key.to_string());
    app.actions.push(Action::ArrangeLibrary {
        pinned: pins,
        playlist_order: Some(order),
    });
}

/// Every unpinned loaded playlist in the selected shelf order, including
/// rows hidden by a search or collapsed folder. A drag snapshots this
/// whole arrangement before applying its new local position.
fn full_playlist_order(app: &App) -> Vec<String> {
    let Some(playlists) = app.library.playlists.get() else {
        return Vec::new();
    };
    let mut entries: Vec<_> = playlists
        .iter()
        .enumerate()
        .map(|(index, playlist)| {
            playlist_entry(
                app.locale,
                playlist,
                index,
                app.user_id().unwrap_or(""),
                false,
                0,
                EntryArt::of(app),
            )
        })
        .collect();
    entries.push(liked_entry(app));
    order_entries(
        app,
        Filter::Playlists,
        selected_sort(app, Filter::Playlists),
        &mut entries,
    );
    let pins = app.settings.library_pins();
    entries
        .iter()
        .map(|entry| entry.ordering_key().to_string())
        .filter(|key| !pins.contains(key))
        .collect()
}

/// Reorders the pin block without disturbing pins on another shelf.
fn drop_row(app: &mut App, entries: &[Entry], pinned_rows: usize, slot: usize, key: &str) {
    let mut pins = app.settings.library_pins();
    pins.retain(|held| held != key);
    if slot <= pinned_rows {
        let anchor = entries[..pinned_rows]
            .iter()
            .skip(slot)
            .map(Entry::ordering_key)
            .find(|held| *held != key);
        let at = anchor
            .and_then(|anchor| pins.iter().position(|held| held == anchor))
            .unwrap_or(pins.len());
        pins.insert(at, key.to_string());
    }
    app.actions.push(Action::ArrangeLibrary {
        pinned: pins,
        playlist_order: None,
    });
}

/// The purple-to-blue Liked Songs tile.
pub fn liked_cover(ui: &egui::Ui, rect: Rect, radius: f32) {
    let texture_id = egui::Id::unique("liked-cover-gradient");
    let texture = ui
        .data(|data| data.get_temp::<egui::TextureHandle>(texture_id))
        .unwrap_or_else(|| {
            let size = 64;
            let lerp = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t) as u8;
            let top_left = [0x45, 0x0a, 0xf5];
            let top_right = [0x6a, 0x3a, 0xe8];
            let bottom_left = [0x8e, 0x9f, 0xe5];
            let bottom_right = [0xc4, 0xef, 0xd9];
            let pixels = (0..size)
                .flat_map(|y| {
                    let y = y as f32 / (size - 1) as f32;
                    (0..size).map(move |x| {
                        let x = x as f32 / (size - 1) as f32;
                        egui::Color32::from_rgb(
                            lerp(
                                lerp(top_left[0], top_right[0], x),
                                lerp(bottom_left[0], bottom_right[0], x),
                                y,
                            ),
                            lerp(
                                lerp(top_left[1], top_right[1], x),
                                lerp(bottom_left[1], bottom_right[1], x),
                                y,
                            ),
                            lerp(
                                lerp(top_left[2], top_right[2], x),
                                lerp(bottom_left[2], bottom_right[2], x),
                                y,
                            ),
                        )
                    })
                })
                .collect();
            let texture = ui.ctx().load_texture(
                "liked-cover-gradient",
                egui::ColorImage::new([size, size], pixels),
                egui::TextureOptions::LINEAR,
            );
            ui.data_mut(|data| data.insert_temp(texture_id, texture.clone()));
            texture
        });
    egui::Image::new(&texture)
        .corner_radius(CornerRadius::same(radius.min(127.0) as u8))
        .paint_at(ui, rect);
    let size = rect.width() * 0.45;
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size));
    Icon::HeartFilled
        .image(egui::Color32::WHITE, size)
        .paint_at(ui, icon_rect);
}

#[cfg(all(test, feature = "demo"))]
mod ordering_tests {
    use super::*;
    use crate::api::models::Playlist;
    use crate::settings::Settings;

    const TEST_ART: EntryArt = EntryArt { row: 64, grid: 300 };

    /// Create an isolated demo application with deliberately nonalphabetical rows
    /// and known recent plays so ordering tests can distinguish each sort mode.
    fn app(name: &str) -> App {
        let root =
            std::env::temp_dir().join(format!("rustispot-order-{name}-{}", std::process::id()));
        let mut app = App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        crate::demo::populate(&mut app);
        app.library.playlists = Loadable::Loaded(
            [
                ("a", "Zebra"),
                ("b", "Alpha"),
                ("c", "alpha"),
                ("d", "Beta"),
            ]
            .into_iter()
            .map(|(id, name)| Playlist {
                id: id.into(),
                name: name.into(),
                uri: format!("spotify:playlist:{id}"),
                ..Default::default()
            })
            .collect(),
        );
        app.recent_contexts = vec![uri("d"), uri("a")];
        app
    }

    #[test]
    fn cover_rail_ranks_pins_before_limiting_the_preview() {
        let mut app = app("rail-pins");
        app.library.playlists = Loadable::Loaded(
            (0..25)
                .map(|i| Playlist {
                    id: i.to_string(),
                    uri: uri(&i.to_string()),
                    ..Default::default()
                })
                .collect(),
        );
        app.settings.pinned_contexts = vec![uri("23"), LIKED_SONGS_KEY.into(), uri("3")];
        let rail = rail_entries(&app);
        assert_eq!(rail[0].page, Page::Playlist("23".into()));
        assert_eq!(rail[1].page, Page::LikedSongs);
        assert_eq!(rail[2].page, Page::Playlist("3".into()));
        assert_eq!(rail[3].page, Page::Playlist("0".into()));
        assert_eq!(
            rail.iter()
                .filter(|row| row.page == Page::Playlist("3".into()))
                .count(),
            1
        );
        app.backend.shutdown();
    }

    /// Drain queued UI actions through the real handler before checking the
    /// resulting saved order, pin state, or filter preference.
    fn apply_actions(app: &mut App) {
        for action in std::mem::take(&mut app.actions) {
            app.apply(action, &egui::Context::default());
        }
    }

    /// Give a fixture playlist the same URI key used by rootlist order and pins.
    fn uri(id: &str) -> String {
        format!("spotify:playlist:{id}")
    }

    /// Project every fixture playlist as a flat row, retaining its library index
    /// and leaving ownership and edit permissions disabled for ordering-only tests.
    fn rows(app: &App) -> Vec<Entry> {
        app.library
            .playlists
            .get()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(index, playlist)| {
                playlist_entry(Locale::English, playlist, index, "", false, 0, TEST_ART)
            })
            .collect()
    }

    /// Extract compact playlist IDs in display order for assertions.
    /// Liked Songs has an empty URI, so its position is represented by an empty ID.
    fn ids(entries: &[Entry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| entry.uri.rsplit(':').next().unwrap())
            .collect()
    }

    /// Build a mixed library with two owned playlists, a foreign collaborative
    /// playlist, and an unknown owner, retaining their original library indices.
    fn ownership_app(name: &str) -> App {
        let mut app = app(name);
        let id = app.user_id().unwrap().to_string();
        let playlists = app.library.playlists.get_mut().unwrap();
        playlists[0].owner.id = Some(id.clone());
        playlists[1].owner.id = Some("someone-else".into());
        playlists[1].collaborative = true;
        playlists[2].owner.id = Some(id);
        // The last playlist has no known owner.
        app
    }

    /// Run the production playlist projection and ordering together so assertions
    /// observe the same filtered, sorted, and pinned rows as the sidebar.
    fn projected(app: &App, needle: &str) -> Vec<Entry> {
        let mut entries = Vec::new();
        playlist_rows(
            app,
            selected_sort(app, Filter::Playlists),
            needle,
            &mut entries,
        );
        order_entries(
            app,
            Filter::Playlists,
            selected_sort(app, Filter::Playlists),
            &mut entries,
        );
        entries
    }

    /// Verify that ownership filtering composes with search and pins while
    /// retaining source indices, sort selection, and the saved local arrangement.
    #[test]
    fn by_you_uses_account_ownership_and_composes_with_search_sort_and_pins() {
        let mut app = ownership_app("by-you");
        app.settings.sidebar_order = [uri("b"), uri("c"), uri("a"), uri("d")].to_vec();
        app.settings.pinned_contexts = [uri("b"), uri("a")].to_vec();
        app.apply(Action::SetLibraryByYou(true), &egui::Context::default());
        let entries = projected(&app, "");
        assert!(entries.iter().any(|entry| entry.liked));
        assert_eq!(
            ids(&entries)
                .into_iter()
                .filter(|id| !id.is_empty())
                .collect::<Vec<_>>(),
            ["a", "c"]
        );
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.uri == uri("c"))
                .unwrap()
                .playlist_index,
            Some(2)
        );
        assert_eq!(ids(&projected(&app, "alpha")), ["c"]);
        assert!(projected(&app, "no match").is_empty());
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(ids(&projected(&app, "alpha")), ["c"]);
        app.settings.pinned_contexts.clear();
        let named = projected(&app, "");
        assert_eq!(
            named
                .iter()
                .filter(|entry| !entry.liked)
                .map(|entry| entry.uri.as_str())
                .collect::<Vec<_>>(),
            [uri("c"), uri("a")]
        );
        app.apply(Action::SetLibraryByYou(false), &egui::Context::default());
        assert_eq!(projected(&app, "").len(), 5);
        assert_eq!(
            app.settings.sidebar_order,
            [uri("b"), uri("c"), uri("a"), uri("d")]
        );
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Name);
        app.backend.shutdown();
    }

    /// Ensure changing accounts reevaluates ownership and that missing or empty
    /// account identities never match playlists whose owners are unknown.
    #[test]
    fn by_you_rechecks_ownership_after_account_changes_and_keeps_missing_owners_out() {
        let mut app = ownership_app("by-you-account");
        app.settings.library_by_you = true;
        app.user.as_mut().unwrap().id = "someone-else".into();
        assert_eq!(ids(&projected(&app, "alpha")), ["b"]);
        app.user = None;
        assert!(projected(&app, "").iter().all(|entry| entry.liked));
        app.library.playlists.get_mut().unwrap()[3].owner.id = Some(String::new());
        assert!(projected(&app, "beta").is_empty());
        app.backend.shutdown();
    }

    /// Ensure the owned view keeps collapsed folders collapsed, hides folders
    /// left empty, and disabling it restores the tree without changing
    /// folder expansion state.
    #[test]
    fn by_you_keeps_collapsed_folders_and_hides_emptied_ones() {
        use crate::player::RootlistEntry;
        let mut app = ownership_app("by-you-folders");
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            RootlistEntry::Playlist(uri("c")),
            RootlistEntry::FolderEnd,
            RootlistEntry::FolderStart {
                id: "empty".into(),
                name: "Empty".into(),
            },
            RootlistEntry::Playlist(uri("b")),
            RootlistEntry::FolderEnd,
        ];
        app.collapsed_folders = vec!["folder".into()];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        assert!(
            projected(&app, "")
                .iter()
                .any(|entry| entry.folder.is_some())
        );
        assert!(
            !projected(&app, "")
                .iter()
                .any(|entry| entry.uri == uri("c"))
        );
        app.settings.library_by_you = true;
        let entries = projected(&app, "");
        let folder = entries
            .iter()
            .find(|entry| {
                entry
                    .folder
                    .as_ref()
                    .is_some_and(|folder| folder.0 == "folder")
            })
            .expect("owned folder stays");
        assert_eq!(folder.folder.as_ref().unwrap().2, 1);
        assert_eq!(folder.depth, 0);
        assert!(!entries.iter().any(|entry| {
            entry
                .folder
                .as_ref()
                .is_some_and(|folder| folder.0 == "empty")
        }));
        // The collapsed folder keeps hiding its owned playlist; the other
        // owned playlist waits at the top level.
        assert!(
            !entries.iter().any(|entry| entry.uri == uri("c")),
            "collapsed folders stay collapsed"
        );
        let top = entries
            .iter()
            .find(|entry| entry.uri == uri("a"))
            .expect("owned top-level playlist stays");
        assert_eq!(top.depth, 0);
        assert!(entries.iter().any(|entry| entry.liked));
        // Expanding reveals the owned playlist inside its folder.
        app.collapsed_folders.clear();
        let expanded = projected(&app, "");
        let inside = expanded
            .iter()
            .find(|entry| entry.uri == uri("c"))
            .expect("owned playlist in its folder");
        assert_eq!(inside.depth, 1);
        app.collapsed_folders = vec!["folder".into()];
        app.settings.library_by_you = false;
        let restored = projected(&app, "");
        assert!(restored.iter().any(|entry| {
            entry
                .folder
                .as_ref()
                .is_some_and(|folder| folder.0 == "empty")
        }));
        assert_eq!(app.collapsed_folders, ["folder"]);
        app.backend.shutdown();
    }

    /// Verify the owned Spotify order keeps folders, uses the first duplicate
    /// rootlist entry, keeps unlisted playlists visible, and applies pins
    /// without rewriting data.
    #[test]
    fn by_you_spotify_order_keeps_folders_first_occurrences_missing_rows_and_pins() {
        use crate::player::RootlistEntry;
        let mut app = ownership_app("by-you-rootlist-index");
        let owner = app.user_id().unwrap().to_string();
        app.library.playlists.get_mut().unwrap()[3].owner.id = Some(owner);
        app.settings.library_by_you = true;
        app.settings.liked_songs_pinned = false;
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.rootlist = vec![
            RootlistEntry::FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            RootlistEntry::Playlist(uri("c")),
            RootlistEntry::Playlist(uri("b")),
            RootlistEntry::FolderEnd,
            RootlistEntry::Playlist(uri("a")),
            RootlistEntry::Playlist(uri("c")),
        ];
        let rootlist = app.rootlist.clone();
        let entries = projected(&app, "");
        let folder = entries
            .iter()
            .find(|entry| entry.folder.is_some())
            .expect("folder stays with the filter on");
        assert_eq!(folder.folder.as_ref().unwrap().2, 1);
        assert_eq!(folder.depth, 0);
        assert_eq!(
            entries
                .iter()
                .find(|entry| entry.uri == uri("c"))
                .expect("owned playlist stays in its folder")
                .depth,
            1
        );
        assert!(!entries.iter().any(|entry| entry.uri == uri("b")));
        assert_eq!(ids(&entries), ["", "c", "a", "d", ""]);
        app.settings.pinned_contexts = vec![uri("a")];
        assert_eq!(ids(&projected(&app, "")), ["a", "", "c", "d", ""]);
        assert_eq!(app.rootlist, rootlist);
        assert_eq!(
            app.library
                .playlists
                .get()
                .unwrap()
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b", "c", "d"]
        );
        app.backend.shutdown();
    }

    /// Check that pre-filter settings load with By You disabled and an enabled
    /// preference survives serialization without requiring a settings migration.
    #[test]
    fn by_you_defaults_off_in_older_settings_and_round_trips() {
        let mut settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(!settings.library_by_you);
        settings.library_by_you = true;
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(restored.library_by_you);
    }

    #[test]
    fn grid_cards_use_smaller_art_than_page_headers() {
        let images = [64, 300, 640]
            .map(|width| crate::api::models::Image {
                url: width.to_string(),
                width: Some(width),
                height: Some(width),
            })
            .to_vec();
        let playlist = Playlist {
            images: images.clone(),
            ..Default::default()
        };
        let entry = playlist_entry(Locale::English, &playlist, 0, "", false, 0, TEST_ART);
        assert_eq!(entry.image.as_deref(), Some("64"));
        assert_eq!(entry.grid_image.as_deref(), Some("300"));
        assert_eq!(pick_image(&images, 640), Some("640"));
    }

    #[test]
    fn library_grid_adds_columns_as_the_sidebar_grows() {
        let narrow = grid_layout(230.0);
        let medium = grid_layout(360.0);
        let wide = grid_layout(500.0);
        assert_eq!(narrow.columns, 2);
        assert_eq!(medium.columns, 3);
        assert_eq!(wide.columns, 4);
        for (width, layout) in [(230.0, narrow), (360.0, medium), (500.0, wide)] {
            let filled = layout.card_width * layout.columns as f32;
            assert!((filled - width).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn grid_pin_and_play_controls_keep_opposite_corners() {
        let cover = Rect::from_min_size(pos2(10.0, 20.0), Vec2::splat(GRID_MIN_CARD_WIDTH));
        let pin = grid_pin_rect(cover);
        let play = grid_play_rect(cover);
        assert!(pin.center().x < cover.center().x && pin.center().y < cover.center().y);
        assert!(play.center().x > cover.center().x && play.center().y > cover.center().y);
        assert!(!pin.intersects(play));
    }

    #[test]
    fn grid_drop_positions_follow_visual_row_order() {
        let layout = grid_layout(360.0);
        let origin = pos2(20.0, 40.0);
        assert_eq!(grid_reorder_slot(pos2(21.0, 41.0), origin, layout, 8), 0);
        assert_eq!(
            grid_reorder_slot(
                pos2(origin.x + layout.card_width, origin.y + 1.0),
                origin,
                layout,
                8,
            ),
            1
        );
        assert_eq!(
            grid_reorder_slot(
                pos2(origin.x + 1.0, origin.y + layout.row_height + 1.0),
                origin,
                layout,
                8,
            ),
            3
        );
    }

    #[test]
    fn name_and_recent_sorts_keep_pins_and_do_not_rewrite_library_data() {
        let mut app = app("sorts");
        let mut entries = rows(&app);
        order_entries(
            &app,
            Filter::Playlists,
            LibrarySort::RecentlyPlayed,
            &mut entries,
        );
        assert_eq!(ids(&entries), ["d", "a", "b", "c"]);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(ids(&entries), ["b", "c", "d", "a"]);
        app.settings.pinned_contexts = vec![uri("a")];
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(ids(&entries), ["a", "b", "c", "d"]);
        assert_eq!(ids(&rows(&app)), ["a", "b", "c", "d"]);
        app.backend.shutdown();
    }

    /// Duplicate saved keys keep their first rank, while rows absent from
    /// the saved order keep their relative positions without changing source data.
    #[test]
    fn ranked_sorts_keep_first_duplicate_and_stable_order_for_missing_entries() {
        use crate::player::RootlistEntry;

        let mut app = app("ranked-sorts");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.recent_contexts = ["c", "a", "c"].map(uri).to_vec();
        app.settings.sidebar_order = ["c", "a", "c"].map(uri).to_vec();
        app.rootlist = ["c", "a", "c"]
            .map(|id| RootlistEntry::Playlist(uri(id)))
            .to_vec();

        for (sort, expected) in [
            (LibrarySort::RecentlyPlayed, ["c", "a", "b", "d"]),
            (LibrarySort::Local, ["b", "d", "c", "a"]),
            (LibrarySort::Spotify, ["c", "a", "b", "d"]),
        ] {
            let mut entries = rows(&app);
            order_entries(&app, Filter::Playlists, sort, &mut entries);
            assert_eq!(ids(&entries), expected, "{sort:?}");
        }

        app.settings.pinned_contexts = ["c", "a", "c"].map(uri).to_vec();
        let mut entries = rows(&app);
        order_entries(&app, Filter::Playlists, LibrarySort::Library, &mut entries);
        assert_eq!(ids(&entries), ["c", "a", "b", "d"]);
        assert_eq!(ids(&rows(&app)), ["a", "b", "c", "d"]);
        app.backend.shutdown();
    }

    #[test]
    fn switching_sort_and_filtered_drag_preserve_the_full_local_arrangement() {
        let mut app = app("saved");
        app.settings.sidebar_order = ["c", "a", "b", "d"].map(uri).to_vec();
        let saved = app.settings.sidebar_order.clone();
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(full_playlist_order(&app), ["b", "c", "d", "a"].map(uri));
        assert_eq!(app.settings.sidebar_order, saved);
        app.rootlist = vec![crate::player::RootlistEntry::Playlist(uri("d"))];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        assert_eq!(
            full_playlist_order(&app),
            saved,
            "a late rootlist cannot replace the chosen local order"
        );
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        let filtered: Vec<_> = rows(&app)
            .into_iter()
            .filter(|row| row.uri == uri("c") || row.uri == uri("a"))
            .rev()
            .collect();
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        assert_eq!(
            selected_sort(&app, Filter::Playlists),
            LibrarySort::Local,
            "recreating a saved arrangement still leaves the automatic sort"
        );
        app.backend.shutdown();
    }

    #[test]
    fn spotify_order_keeps_nested_folders_and_pins_visible_when_collapsed() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folders");
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("b")),
        ];
        app.collapsed_folders = vec!["inner".into()];
        app.settings.pinned_contexts = vec![uri("b")];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.name.as_str(), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Alpha", 0),
                ("Outer", 0),
                ("Zebra", 1),
                ("Inner", 1),
                ("Beta", 0)
            ]
        );
        app.collapsed_folders.clear();
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.name.as_str(), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Alpha", 0),
                ("Outer", 0),
                ("Zebra", 1),
                ("Inner", 1),
                ("alpha", 2),
                ("Beta", 0)
            ]
        );
        app.backend.shutdown();
    }

    /// Name keeps playlists in their folders, as Spotify does: each folder's
    /// rows follow it in name order, folders sort among their siblings by
    /// name, and a pin still comes out of its folder to the top (#651).
    #[test]
    fn name_order_sorts_within_each_folder() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("name-folders");
        app.settings.liked_songs_pinned = false;
        app.settings.pinned_contexts.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        app.rootlist = vec![
            FolderStart {
                id: "outer".into(),
                name: "Outer".into(),
            },
            Playlist(uri("a")),
            FolderStart {
                id: "inner".into(),
                name: "Inner".into(),
            },
            Playlist(uri("c")),
            Playlist(uri("b")),
            FolderEnd,
            FolderEnd,
            Playlist(uri("d")),
        ];
        let rows = |app: &App| {
            projected(app, "")
                .iter()
                .map(|row| (row.name.clone(), row.depth))
                .collect::<Vec<_>>()
        };
        let expected = |rows: &[(&str, u8)]| {
            rows.iter()
                .map(|(name, depth)| (name.to_string(), *depth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(&app),
            expected(&[
                ("Beta", 0),
                ("Liked Songs", 0),
                ("Outer", 0),
                ("Inner", 1),
                ("Alpha", 2),
                ("alpha", 2),
                ("Zebra", 1),
            ])
        );
        app.settings.pinned_contexts = vec![uri("b")];
        assert_eq!(
            rows(&app),
            expected(&[
                ("Alpha", 0),
                ("Beta", 0),
                ("Liked Songs", 0),
                ("Outer", 0),
                ("Inner", 1),
                ("alpha", 2),
                ("Zebra", 1),
            ])
        );
        // A search still lists matching playlists flat.
        assert!(projected(&app, "a").iter().all(|row| row.depth == 0));
        app.backend.shutdown();
    }

    #[test]
    fn permute_places_each_entry_at_its_rank() {
        let mut items = ['a', 'b', 'c', 'd', 'e'];
        permute(&mut items, &[3, 0, 4, 1, 2]);
        assert_eq!(items, ['d', 'a', 'e', 'b', 'c']);
    }

    #[test]
    fn dragging_before_a_collapsed_folder_and_unpinning_keep_the_drop_position() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-drop");
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("b")),
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("d")),
            Playlist(uri("a")),
        ];
        app.collapsed_folders = vec!["folder".into()];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        drop_playlist_row(&mut app, &entries, 0, 0, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.sidebar_order, ["a", "b", "c", "d"].map(uri));
        app.settings.sidebar_order.clear();
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        app.settings.pinned_contexts = vec![uri("a")];
        let mut entries = rows(&app);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        drop_playlist_row(&mut app, &entries, 1, 2, &uri("a"));
        apply_actions(&mut app);
        assert_eq!(app.settings.library_pins(), [LIKED_SONGS_KEY]);
        assert_eq!(app.settings.sidebar_order, ["b", "a", "c", "d"].map(uri));
        app.backend.shutdown();
    }

    #[test]
    fn folder_names_and_subtitles_follow_the_locale() {
        use crate::i18n::Locale;
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-locale");
        app.locale = Locale::German;
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: String::new(),
            },
            Playlist(uri("a")),
            Playlist(uri("b")),
            FolderEnd,
        ];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        assert_eq!(entries[0].name, "Ordner");
        assert_eq!(entries[0].subtitle, "Ordner • 2 Playlists");
        assert_eq!(entries[0].grid_subtitle, "2 Playlists");
        app.backend.shutdown();
    }

    #[test]
    fn added_sort_uses_actual_instants_and_keeps_missing_dates_last() {
        let mut app = app("dates");
        let mut entries = rows(&app);
        for (row, value) in entries.iter_mut().zip([
            Some("2026-09-09T09:00:00Z"),
            Some("2026-09-09T10:00:00+02:00"),
            None,
            Some("unknown"),
        ]) {
            row.added_at = saved_time(value);
        }
        entries.swap(0, 1);
        order_entries(
            &app,
            Filter::Albums,
            LibrarySort::RecentlyAdded,
            &mut entries,
        );
        assert_eq!(ids(&entries), ["a", "b", "c", "d"]);
        assert!(!LibrarySort::RecentlyAdded.supports(Filter::Playlists));
        assert!(!LibrarySort::RecentlyAdded.supports(Filter::Artists));
        assert!(LibrarySort::RecentlyAdded.supports(Filter::Podcasts));
        app.backend.shutdown();
    }

    /// The dates are read for the order that needs them, and for no other.
    #[test]
    fn a_shelf_reads_its_dates_only_to_sort_by_them() {
        use crate::api::models::{Album, SavedAlbum, SavedShow, Show};
        let mut app = app("shelf-dates");
        let dates = [
            ("x", "2026-09-09T09:00:00Z"),
            ("y", "2026-09-10T09:00:00Z"),
            ("z", "2026-09-08T09:00:00Z"),
        ];
        app.library.albums.items = dates
            .iter()
            .map(|(id, date)| SavedAlbum {
                added_at: Some((*date).into()),
                album: Album {
                    id: (*id).into(),
                    uri: (*id).into(),
                    name: (*id).into(),
                    ..Default::default()
                },
            })
            .collect();
        app.library.shows.items = dates
            .iter()
            .map(|(id, date)| SavedShow {
                added_at: Some((*date).into()),
                show: Show {
                    id: (*id).into(),
                    uri: (*id).into(),
                    name: (*id).into(),
                    ..Default::default()
                },
            })
            .collect();
        for shelf in [Filter::Albums, Filter::Podcasts] {
            for (sort, expected, dated) in [
                (LibrarySort::Library, ["x", "y", "z"], false),
                (LibrarySort::Name, ["x", "y", "z"], false),
                (LibrarySort::RecentlyAdded, ["y", "x", "z"], true),
            ] {
                app.settings.library_sort.insert(shelf, sort);
                let entries = collect_library(&mut app, shelf).entries;
                let uris: Vec<&str> = entries.iter().map(|entry| entry.uri.as_str()).collect();
                assert_eq!(uris, expected, "{shelf:?} by {sort:?}");
                assert!(
                    entries
                        .iter()
                        .all(|entry| entry.added_at.is_some() == dated),
                    "{shelf:?} by {sort:?}"
                );
            }
        }
        app.backend.shutdown();
    }

    /// Two folders of one name keep their own rows, and every row follows the
    /// folders that hold it, however deep.
    #[test]
    fn name_order_keeps_every_row_under_its_own_folders() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("folder-names");
        let folder = |id: &str, name: &str| FolderStart {
            id: id.into(),
            name: name.into(),
        };
        app.rootlist = vec![
            folder("2", "Mix"),
            Playlist(uri("a")),
            folder("3", "Inner"),
            Playlist(uri("c")),
            FolderEnd,
            FolderEnd,
            folder("1", "mix"),
            Playlist(uri("b")),
            FolderEnd,
            Playlist(uri("d")),
        ];
        let mut entries = vec![];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Name, &mut entries);
        assert_eq!(
            entries
                .iter()
                .map(|row| (row.name.as_str(), row.depth))
                .collect::<Vec<_>>(),
            [
                ("Beta", 0),
                ("mix", 0),
                ("Alpha", 1),
                ("Mix", 0),
                ("Inner", 1),
                ("alpha", 2),
                ("Zebra", 1),
            ]
        );
        app.backend.shutdown();
    }

    #[test]
    fn preferences_round_trip_and_new_playlists_still_precede_saved_order() {
        let mut app = app("migration");
        app.settings = serde_json::from_str(
            r#"{"sidebar_order":["spotify:playlist:c","spotify:playlist:a","spotify:playlist:b"]}"#,
        )
        .unwrap();
        assert_eq!(selected_sort(&app, Filter::Playlists), LibrarySort::Local);
        assert_eq!(selected_sort(&app, Filter::Albums), LibrarySort::Library);
        assert_eq!(full_playlist_order(&app), ["d", "c", "a", "b"].map(uri));
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        app.settings
            .library_sort
            .insert(Filter::Albums, LibrarySort::RecentlyAdded);
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(restored, app.settings);
        app.backend.shutdown();
    }

    #[test]
    fn dropping_at_the_end_of_the_pin_block_keeps_the_item_pinned() {
        let mut app = app("pin-boundary");
        app.settings.pinned_contexts = [uri("d"), uri("a")].to_vec();
        let mut entries = rows(&app);
        entries.push(liked_entry(&app));
        order_entries(
            &app,
            Filter::Playlists,
            selected_sort(&app, Filter::Playlists),
            &mut entries,
        );

        drop_playlist_row(&mut app, &entries, 3, 3, LIKED_SONGS_KEY);
        apply_actions(&mut app);

        assert_eq!(
            app.settings.library_pins(),
            [uri("d"), uri("a"), LIKED_SONGS_KEY.into()]
        );
        app.backend.shutdown();
    }

    #[test]
    fn liked_songs_moves_among_pins_and_retains_its_local_position() {
        let mut app = app("liked-position");
        app.settings.pinned_contexts = [uri("d"), uri("a")].to_vec();
        let ordered = |app: &App| {
            let mut entries = rows(app);
            entries.push(liked_entry(app));
            order_entries(
                app,
                Filter::Playlists,
                selected_sort(app, Filter::Playlists),
                &mut entries,
            );
            entries
        };
        let entries = ordered(&app);
        assert_eq!(entries[0].ordering_key(), LIKED_SONGS_KEY);
        drop_playlist_row(&mut app, &entries, 3, 2, LIKED_SONGS_KEY);
        assert_eq!(
            app.settings.library_pins()[0],
            LIKED_SONGS_KEY,
            "the view only emits an action"
        );
        apply_actions(&mut app);
        assert_eq!(
            app.settings.library_pins(),
            [uri("d"), LIKED_SONGS_KEY.into(), uri("a")]
        );
        assert!(app.settings.sidebar_order.is_empty());
        let entries = ordered(&app);
        drop_playlist_row(&mut app, &entries, 3, 4, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert!(!app.settings.liked_songs_pinned);
        let saved = [uri("b"), LIKED_SONGS_KEY.into(), uri("c")];
        assert_eq!(full_playlist_order(&app), saved);
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Name);
        assert_eq!(
            full_playlist_order(&app),
            [uri("b"), uri("c"), LIKED_SONGS_KEY.into()]
        );
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Local);
        app.rootlist = vec![crate::player::RootlistEntry::Playlist(uri("c"))];
        app.user.as_mut().unwrap().id = "another-account".into();
        app.settings =
            serde_json::from_str(&serde_json::to_string(&app.settings).unwrap()).unwrap();
        assert_eq!(
            full_playlist_order(&app),
            saved,
            "restart and account/rootlist changes preserve the local placement"
        );
        let filtered: Vec<_> = ordered(&app)
            .into_iter()
            .filter(|entry| entry.uri == uri("c") || entry.uri == uri("b"))
            .collect();
        drop_playlist_row(&mut app, &filtered, 0, 0, &uri("c"));
        apply_actions(&mut app);
        assert_eq!(
            full_playlist_order(&app),
            [uri("c"), uri("b"), LIKED_SONGS_KEY.into()],
            "a hidden Liked Songs keeps its place in the full arrangement"
        );
        assert!(
            liked_entry(&app).uri.is_empty(),
            "the ordering key is never a Spotify URI"
        );
        app.backend.shutdown();
    }

    #[test]
    fn unpinned_liked_songs_follows_recent_play_and_spotify_order_without_entering_folders() {
        use crate::player::RootlistEntry::{FolderEnd, FolderStart, Playlist};
        let mut app = app("liked-sorts");
        app.settings.liked_songs_pinned = false;
        app.recent_contexts = vec![
            uri("a"),
            format!("spotify:user:{}:collection", app.user_id().unwrap()),
            uri("c"),
        ];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::RecentlyPlayed);
        assert_eq!(
            full_playlist_order(&app),
            [
                uri("a"),
                LIKED_SONGS_KEY.into(),
                uri("c"),
                uri("b"),
                uri("d")
            ]
        );
        app.rootlist = vec![
            FolderStart {
                id: "folder".into(),
                name: "Folder".into(),
            },
            Playlist(uri("c")),
            FolderEnd,
            Playlist(uri("a")),
        ];
        app.collapsed_folders = vec!["folder".into()];
        app.settings
            .library_sort
            .insert(Filter::Playlists, LibrarySort::Spotify);
        let mut entries = vec![liked_entry(&app)];
        folder_rows(&app, "", &mut entries);
        order_entries(&app, Filter::Playlists, LibrarySort::Spotify, &mut entries);
        assert!(entries.last().unwrap().liked);
        assert_eq!(entries.last().unwrap().depth, 0);
        drop_playlist_row(&mut app, &entries, 0, 0, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert_eq!(
            full_playlist_order(&app),
            [
                LIKED_SONGS_KEY.into(),
                uri("c"),
                uri("a"),
                uri("b"),
                uri("d")
            ]
        );
        let mut entries = rows(&app);
        entries.push(liked_entry(&app));
        let end = entries.len();
        drop_playlist_row(&mut app, &entries, 0, end, LIKED_SONGS_KEY);
        apply_actions(&mut app);
        assert_eq!(full_playlist_order(&app).last().unwrap(), LIKED_SONGS_KEY);
        app.backend.shutdown();
    }
}

#[cfg(test)]
mod fold_tests {
    use super::*;

    #[test]
    fn cover_fold_interpolates_size_and_place_between_row_and_rail() {
        let open = Rect::from_center_size(pos2(30.0, 30.0), Vec2::splat(ROW_ART));
        let rail = Rect::from_center_size(pos2(42.0, 29.0), Vec2::splat(RAIL_COVER));
        assert_eq!(lerp_rect(open, rail, 0.0), open);
        assert_eq!(lerp_rect(open, rail, 1.0), rail);
        let mid = lerp_rect(open, rail, 0.5);
        assert!((mid.width() - 46.0).abs() < 0.01);
        assert!(mid.center().x > open.center().x && mid.center().x < rail.center().x);
        assert_eq!(lerp(250.0, RAIL_WIDTH, 0.0), 250.0);
        assert_eq!(lerp(250.0, RAIL_WIDTH, 1.0), RAIL_WIDTH);
        let width = lerp(250.0, RAIL_WIDTH, 0.5);
        assert!(width < 250.0 && width > RAIL_WIDTH);
    }

    #[test]
    fn fold_scroll_keeps_a_shared_entry_when_row_heights_differ() {
        let compact_top = open_entry_top(8, COMPACT_ROW_HEIGHT, None);
        let rail_top = 8.0 * 64.0;
        let viewport_y = 0.0;
        let compact_offset = anchored_offset(compact_top, viewport_y);
        let rail_offset = anchored_offset(rail_top, viewport_y);
        assert_eq!(compact_offset, 8.0 * COMPACT_ROW_HEIGHT);
        assert_eq!(rail_offset, 8.0 * 64.0);
        assert_ne!(compact_offset, rail_offset);
        let mid = lerp(compact_top, rail_top, 0.5);
        assert_eq!(
            anchored_offset(mid, viewport_y),
            lerp(compact_offset, rail_offset, 0.5)
        );
    }
}
