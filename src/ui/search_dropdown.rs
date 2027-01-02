//! The list that drops from the top bar's search field.
//!
//! Clicking the field opens it with recent searches; typing fills it with
//! the best matches as each debounced search answers. Enter, or its first
//! row, opens the full Search page. Picking a match plays the song or opens
//! its page without leaving the one underneath for the Search page.

use std::sync::Arc;

use egui::{CornerRadius, Rect, Sense, Vec2, pos2, vec2};

use crate::api::models::{Album, Artist, ArtistRef, Playlist, SearchResults, Track, pick_image};
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Loadable, Page};
use crate::theme::{self, Icon};

/// How many recent searches the empty field offers.
const RECENT_ROWS: usize = 6;
/// How many matches follow the "search for" row.
const MATCH_ROWS: usize = 7;
const ROW_HEIGHT: f32 = 52.0;
const PLAIN_ROW_HEIGHT: f32 = 40.0;
const COVER: f32 = 40.0;
/// The list is never narrower than this, however tight the bar squeezes
/// the field above it.
const MIN_WIDTH: f32 = 360.0;
/// The space between the field and the list.
const GAP: f32 = 6.0;
/// How long the list takes to come in, and how far under its place it starts.
const ARRIVE_S: f32 = 0.12;
const ARRIVE_RISE: f32 = 4.0;
/// Placeholder rows under "search for" while the first matches load.
const SKELETON_ROWS: usize = 4;
/// The room the + button takes at a row's right edge.
const SAVE_WIDTH: f32 = 36.0;

pub fn state_id() -> egui::Id {
    egui::Id::unique("global-search-dropdown")
}

/// What the dropdown keeps between frames, in egui's temporary memory.
#[derive(Clone, Default)]
pub struct DropdownState {
    pub open: bool,
    /// The row the arrow keys picked, if any.
    pub highlight: Option<usize>,
    /// Where the list was drawn last frame, so a press inside it does not
    /// count as a press outside that closes it.
    pub rect: Option<Rect>,
    /// When the list came up, for its arrival.
    since: Option<f64>,
    /// Play or Save activated by the preceding primary click, if any.
    last_control: Option<egui::Id>,
    /// The last results that arrived, and the search serial they answered.
    /// While the next search is under way the list keeps showing these
    /// instead of flashing empty on every pause in typing.
    results: Option<(u64, Arc<SearchResults>)>,
}

impl DropdownState {
    pub fn load(ctx: &egui::Context) -> Self {
        ctx.data(|data| data.get_temp(state_id()))
            .unwrap_or_default()
    }

    pub fn store(self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(state_id(), self));
    }

    pub fn close(&mut self) {
        self.open = false;
        self.last_control = None;
        self.highlight = None;
        self.rect = None;
        self.since = None;
    }

    /// Return the action that closes the list. Play and Save keep the
    /// field focused and dispatch at most once per sequence of clicks.
    pub(super) fn handle_pick(
        &mut self,
        app: &mut App,
        ctx: &egui::Context,
        field: egui::Id,
        rows: &[Suggestion],
        pick: Option<Pick>,
    ) -> Option<Action> {
        // egui counts clicks across buttons. Only a primary click that
        // activated this control can make the next one a repeat.
        let previous = self.last_control;
        if ctx.input(|input| input.pointer.any_click()) {
            self.last_control = None;
        }
        match pick? {
            Pick::Row(row) => Some(rows[row].action()),
            Pick::Control {
                action,
                close: true,
            } => Some(action),
            Pick::Control {
                action,
                close: false,
            } => {
                let primary = egui::PointerButton::Primary;
                let target = ctx.interaction_snapshot(|snapshot| snapshot.clicked);
                let repeat = target.is_some()
                    && target == previous
                    && ctx.input(|input| {
                        input.pointer.button_double_clicked(primary)
                            || input.pointer.button_triple_clicked(primary)
                    });
                if ctx.input(|input| input.pointer.primary_clicked()) {
                    self.last_control = target;
                }
                if !repeat {
                    app.actions.push(action);
                }
                ctx.memory_mut(|memory| memory.request_focus(field));
                None
            }
        }
    }

    /// Keep the newest answer, cloning it only once per search.
    fn remember(&mut self, serial: u64, results: &Loadable<SearchResults>) {
        if let Loadable::Loaded(results) = results
            && self
                .results
                .as_ref()
                .is_none_or(|(seen, _)| *seen != serial)
        {
            self.results = Some((serial, Arc::new(results.clone())));
        }
    }
}

/// What a press in the list asks for.
#[derive(Debug)]
pub enum Pick {
    /// The row itself: what Enter on it does.
    Row(usize),
    /// A control inside a row: the cover's play button, an artist link or
    /// the + button. `close` when it leaves the list behind.
    Control { action: Action, close: bool },
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum Suggestion {
    /// A query from Recent searches, shown while the field is empty.
    Recent(String),
    /// The query as typed: opens the Search page, as Enter does.
    SearchFor(String),
    Track(Box<Track>),
    Artist(Artist),
    Album(Box<Album>),
    Playlist(Playlist),
}

impl Suggestion {
    /// What choosing the row does.
    pub fn action(&self) -> Action {
        match self {
            Self::Recent(query) | Self::SearchFor(query) => Action::Search(query.clone()),
            // A match plays on its own, as on the Search page, and Spotify
            // carries on from it.
            Self::Track(track) => Action::PlayUris {
                uris: vec![track.uri.clone()],
                index: 0,
            },
            Self::Artist(artist) => Action::Open(Page::Artist(artist.id.clone())),
            Self::Album(album) => Action::Open(Page::Album(album.id.clone())),
            Self::Playlist(playlist) => Action::Open(Page::Playlist(playlist.id.clone())),
        }
    }

    /// What the cover's play button plays and the + button saves.
    fn uri(&self) -> Option<&str> {
        let uri = match self {
            Self::Recent(_) | Self::SearchFor(_) => return None,
            Self::Track(track) => &track.uri,
            Self::Artist(artist) => &artist.uri,
            Self::Album(album) => &album.uri,
            Self::Playlist(playlist) => &playlist.uri,
        };
        (!uri.is_empty()).then_some(uri.as_str())
    }

    /// The artists the line under the title links to.
    fn artists(&self) -> &[ArtistRef] {
        match self {
            Self::Track(track) => &track.artists,
            Self::Album(album) => &album.artists,
            _ => &[],
        }
    }
}

/// Whether the first matches for the typed query are still on their way:
/// nothing has answered since the field was last empty, and the search has
/// not failed.
pub fn loading(app: &App, state: &DropdownState) -> bool {
    !app.search.query.trim().is_empty()
        && state.results.is_none()
        && !matches!(app.search.results, Loadable::Failed(_))
}

/// The rows for what the field holds.
///
/// An empty field offers recent searches. A query always starts with the
/// row that searches for it, then the matches Spotify ranked best: an
/// artist whose name is what was typed goes first, as the Search page's top
/// result does, then a few songs, then the best artist, album and playlist.
pub fn suggestions(
    query: &str,
    history: &[String],
    results: Option<&SearchResults>,
) -> Vec<Suggestion> {
    let query = query.trim();
    if query.is_empty() {
        return history
            .iter()
            .take(RECENT_ROWS)
            .cloned()
            .map(Suggestion::Recent)
            .collect();
    }
    let mut rows = vec![Suggestion::SearchFor(query.to_string())];
    let Some(results) = results else {
        return rows;
    };
    fn first<T>(page: Option<&crate::api::models::Page<T>>) -> Option<&T> {
        page.and_then(|page| page.items.first())
    }
    let artist: Option<&Artist> = first(results.artists.as_ref());
    let named = artist.filter(|artist| artist.name.trim().eq_ignore_ascii_case(query));
    let mut matches = Vec::new();
    if let Some(artist) = named {
        matches.push(Suggestion::Artist(artist.clone()));
    }
    if let Some(tracks) = &results.tracks {
        matches.extend(
            tracks
                .items
                .iter()
                .take(3)
                .map(|track| Suggestion::Track(Box::new(track.clone()))),
        );
    }
    if named.is_none()
        && let Some(artist) = artist
    {
        matches.push(Suggestion::Artist(artist.clone()));
    }
    if let Some(album) = first(results.albums.as_ref()) {
        matches.push(Suggestion::Album(Box::new(album.clone())));
    }
    if let Some(playlist) = first(results.playlists.as_ref()) {
        matches.push(Suggestion::Playlist(playlist.clone()));
    }
    rows.extend(matches.into_iter().take(MATCH_ROWS));
    rows
}

/// The rows the list shows this frame, for the arrow keys and Enter.
pub fn rows(app: &App, state: &mut DropdownState) -> Vec<Suggestion> {
    if app.search.query.trim().is_empty() {
        state.results = None;
    } else {
        state.remember(app.search.serial, &app.search.results);
    }
    suggestions(
        &app.search.query,
        &app.settings.search_history,
        state.results.as_ref().map(|(_, results)| results.as_ref()),
    )
}

/// Draw the list under `field`. Returns what was pressed in it.
pub fn show(
    app: &mut App,
    ctx: &egui::Context,
    field: Rect,
    rows: &[Suggestion],
    state: &mut DropdownState,
) -> Option<Pick> {
    if rows.is_empty() {
        state.rect = None;
        state.since = None;
        return None;
    }
    let (now, step) = ctx.input(|input| (input.time, input.predicted_dt));
    let since = *state.since.get_or_insert(now);
    // Half a frame ahead, so the first frame is not blank.
    let shown = arrived(
        (now - since) as f32 + step * 0.5,
        crate::motion::seconds(ctx, ARRIVE_S),
    );
    if shown < 1.0 {
        ctx.request_repaint();
    }
    let palette = app.palette;
    let screen = ctx.content_rect();
    let width = field.width().max(MIN_WIDTH).min(screen.width() - 2.0 * GAP);
    let left = field.left().min(screen.right() - GAP - width).max(GAP);
    let loading = loading(app, state);
    let mut picked = None;
    let area = egui::Area::new(state_id())
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(left, field.bottom() + GAP))
        .fade_in(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(shown);
            super::widgets::menu_frame(&palette).show(ui, |ui| {
                ui.set_width(width - 12.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                if app.search.query.trim().is_empty() {
                    heading(ui, app, &gettext(app.locale, "Recent searches"));
                }
                for (index, row) in rows.iter().enumerate() {
                    let (response, control) =
                        suggestion_row(ui, app, index, row, state.highlight == Some(index));
                    if let Some((action, close)) = control {
                        picked = Some(Pick::Control { action, close });
                    } else if response.clicked() {
                        picked = Some(Pick::Row(index));
                    }
                }
                if loading {
                    awaited_rows(ui, app);
                }
            });
        });
    // Only the picture moves; the rows are hit where they will come to rest.
    let below = ARRIVE_RISE * (1.0 - super::EASE_OUT.ease(shown));
    ctx.transform_layer_shapes_after_rounding(
        area.response.layer_id,
        egui::emath::TSTransform::from_translation(vec2(0.0, below)),
    );
    state.rect = Some(area.response.rect);
    picked
}

/// How far the list has come in, 0 to 1, `age` seconds after it came up;
/// all the way when it takes no time.
fn arrived(age: f32, seconds: f32) -> f32 {
    if seconds <= 0.0 {
        1.0
    } else {
        (age / seconds).clamp(0.0, 1.0)
    }
}

fn heading(ui: &mut egui::Ui, app: &App, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().text(
        pos2(rect.left() + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        theme::semibold(12.5),
        app.palette.secondary,
    );
}

/// The rows still to come, each a cover beside a name and its kind.
fn awaited_rows(ui: &mut egui::Ui, app: &App) {
    let response = super::widgets::skeleton_list(
        ui,
        &app.palette,
        SKELETON_ROWS,
        ROW_HEIGHT,
        0.0,
        |skeleton, painter, index, rect| {
            let cover = Rect::from_center_size(
                pos2(rect.left() + 8.0 + COVER / 2.0, rect.center().y),
                Vec2::splat(COVER),
            );
            skeleton.bar(painter, cover, 4.0);
            let left = cover.right() + 12.0;
            let room = (rect.right() - 10.0 - left).max(0.0);
            let share = |line| super::widgets::skeleton_share(index, line);
            skeleton.line(painter, left, rect.center().y - 9.0, room * share(0), 10.0);
            skeleton.line(painter, left, rect.center().y + 10.0, room * share(1), 8.0);
        },
    );
    super::widgets::loading_label(&response, app.locale);
}

/// Draw one row. Besides the row's own response, returns the action a
/// control inside it asked for, and whether that closes the list.
fn suggestion_row(
    ui: &mut egui::Ui,
    app: &App,
    index: usize,
    row: &Suggestion,
    highlighted: bool,
) -> (egui::Response, Option<(Action, bool)>) {
    let palette = app.palette;
    let locale = app.locale;
    let art = app.art_px(COVER);
    // The cover or icon, the title, and the line under it.
    let (cover, round, title, subtitle): (Result<Option<&str>, Icon>, bool, &str, String) =
        match row {
            Suggestion::Recent(query) => (Err(Icon::Clock), false, query, String::new()),
            Suggestion::SearchFor(query) => (Err(Icon::Search), false, query, String::new()),
            Suggestion::Track(track) => (
                Ok(track.image(art)),
                false,
                &track.name,
                format!("{} • ", gettext(locale, "Song")),
            ),
            Suggestion::Artist(artist) => (
                Ok(pick_image(&artist.images, art)),
                true,
                &artist.name,
                gettext(locale, "Artist").into_owned(),
            ),
            Suggestion::Album(album) => (
                Ok(pick_image(&album.images, art)),
                false,
                &album.name,
                format!("{} • ", gettext(locale, "Album")),
            ),
            Suggestion::Playlist(playlist) => (
                Ok(pick_image(&playlist.images, art)),
                false,
                &playlist.name,
                match playlist.owner.display_name.as_deref() {
                    Some(owner) => format!("{} • {owner}", gettext(locale, "Playlist")),
                    None => gettext(locale, "Playlist").into_owned(),
                },
            ),
        };
    let height = if subtitle.is_empty() {
        PLAIN_ROW_HEIGHT
    } else {
        ROW_HEIGHT
    };
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title));
    theme::focus_ring(ui, &response);
    let row_hovered = ui.rect_contains_pointer(rect);
    let mut control = None;
    // The + sits at the right edge of rows that can be saved or followed;
    // a playlist of the user's own is in the library already.
    let save_uri = row.uri().filter(|_| match row {
        Suggestion::Playlist(playlist) => {
            playlist.owner.id.is_none() || playlist.owner.id.as_deref() != app.user_id()
        }
        _ => true,
    });
    let right = if save_uri.is_some() {
        rect.right() - SAVE_WIDTH
    } else {
        rect.right()
    };
    if ui.is_rect_visible(rect) {
        // The keyboard's row is lit at once: it moves faster than a fade.
        let lit = crate::motion::fade(ui, response.id, row_hovered).max(f32::from(highlighted));
        if lit > 0.0 {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(6),
                palette.surface_hover.gamma_multiply(lit),
            );
        }
        let cover_rect = Rect::from_center_size(
            pos2(rect.left() + 8.0 + COVER / 2.0, rect.center().y),
            Vec2::splat(COVER),
        );
        match cover {
            Ok(url) => super::widgets::paint_cover(
                ui,
                &palette,
                url,
                cover_rect,
                if round { COVER / 2.0 } else { 4.0 },
                Icon::Music,
                Some(app.backend.art()),
            ),
            Err(icon) => theme::paint_icon(ui, icon, cover_rect, 18.0, palette.secondary),
        }
        if let Some(uri) = row.uri()
            && let Some(action) =
                cover_play(ui, app, index, row, uri, cover_rect, round, row_hovered)
        {
            control = Some((action, false));
        }
        let left = cover_rect.right() + 12.0;
        let wrap = (right - 10.0 - left).max(0.0);
        let title_galley = crate::bidi::layout(
            ui.painter(),
            title,
            theme::medium(14.0),
            palette.text,
            wrap,
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        if subtitle.is_empty() {
            let text = Rect::from_min_max(
                pos2(left, rect.center().y - title_galley.size().y / 2.0),
                pos2(left + wrap, rect.center().y + title_galley.size().y / 2.0),
            );
            ui.painter().galley(
                crate::bidi::galley_pos(text, &title_galley),
                title_galley,
                palette.text,
            );
        } else {
            let sub_galley = crate::bidi::layout(
                ui.painter(),
                &subtitle,
                theme::regular(12.5),
                palette.secondary,
                wrap,
                1,
                Some(crate::bidi::ELLIPSIS),
            );
            let top = rect.center().y - (title_galley.size().y + 2.0 + sub_galley.size().y) / 2.0;
            let title_rect =
                Rect::from_min_size(pos2(left, top), vec2(wrap, title_galley.size().y));
            let sub_rect = Rect::from_min_size(
                pos2(left, title_rect.bottom() + 2.0),
                vec2(wrap, sub_galley.size().y),
            );
            ui.painter().galley(
                crate::bidi::galley_pos(title_rect, &title_galley),
                title_galley,
                palette.text,
            );
            let artists = row.artists();
            if artists.is_empty() {
                ui.painter().galley(
                    crate::bidi::galley_pos(sub_rect, &sub_galley),
                    sub_galley,
                    palette.secondary,
                );
            } else if let Some(action) = artist_links(ui, app, index, &subtitle, artists, sub_rect)
            {
                control = Some((action, true));
            }
        }
    }
    if let Some(uri) = save_uri
        && let Some(action) = save_button(ui, app, row, uri, rect)
    {
        control = Some((action, false));
    }
    (response, control)
}

/// The play button over a row's cover, shown while the row is hovered:
/// a song plays on its own, anything else plays as a context. On what is
/// already playing it pauses and resumes instead.
#[allow(clippy::too_many_arguments)]
fn cover_play(
    ui: &mut egui::Ui,
    app: &App,
    index: usize,
    row: &Suggestion,
    uri: &str,
    cover: Rect,
    round: bool,
    row_hovered: bool,
) -> Option<Action> {
    let label = gettext(app.locale, "Play");
    let play = ui.interact(
        cover,
        ui.scope_id().with(("search-dropdown-play", index)),
        Sense::click(),
    );
    play.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let current = match row {
        Suggestion::Track(_) => match app.frame_now() {
            Some(now) => now.uri == uri,
            None => app.now_playing().is_some_and(|now| now.uri == uri),
        },
        _ => app.playing_context_uri().as_deref() == Some(uri),
    };
    if row_hovered || play.has_focus() {
        let radius = if round { COVER / 2.0 } else { 4.0 };
        ui.painter().rect_filled(
            cover,
            CornerRadius::same(radius as u8),
            egui::Color32::from_black_alpha(130),
        );
        let icon = if current && app.believed_playing() {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let size = 18.0;
        let color = if play.hovered() {
            app.palette.accent
        } else {
            egui::Color32::WHITE
        };
        icon.image(color, size).paint_at(
            ui,
            Rect::from_center_size(
                cover.center() + theme::play_glyph_offset(icon, size),
                Vec2::splat(size),
            ),
        );
    }
    theme::focus_ring(ui, &play);
    if !play.clicked() {
        return None;
    }
    Some(if current {
        Action::TogglePlay
    } else if let Suggestion::Track(track) = row {
        Action::PlayUris {
            uris: vec![track.uri.clone()],
            index: 0,
        }
    } else {
        Action::PlayContext {
            uri: uri.to_string(),
            offset_uri: None,
            offset_index: None,
        }
    })
}

/// The line under a song or album: its kind, then each artist as a link to
/// the artist's page. The title itself is not a link: the row is.
fn artist_links(
    ui: &mut egui::Ui,
    app: &App,
    index: usize,
    kind: &str,
    artists: &[ArtistRef],
    rect: Rect,
) -> Option<Action> {
    let palette = app.palette;
    let font = theme::regular(12.5);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("search-dropdown-artists", index))
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.x = 0.0;
    theme::text(&mut child, kind, font.clone(), palette.secondary);
    let mut action = None;
    for (position, artist) in artists.iter().enumerate() {
        if position > 0 {
            theme::text(&mut child, ", ", font.clone(), palette.secondary);
        }
        if child.available_width() <= 0.0 {
            break;
        }
        match artist.id.as_deref().filter(|id| !id.is_empty()) {
            Some(id) => {
                let link = theme::link(&mut child, &artist.name, font.clone(), palette.secondary);
                if link.clicked() {
                    action = Some(Action::Open(Page::Artist(id.to_string())));
                }
            }
            None => {
                theme::text(&mut child, &artist.name, font.clone(), palette.secondary);
            }
        }
    }
    action
}

/// The + at a row's right edge: saves the song to Liked Songs, adds an
/// album or playlist to the library, or follows an artist. Once saved it
/// shows a green check, which undoes it.
fn save_button(
    ui: &mut egui::Ui,
    app: &App,
    row: &Suggestion,
    uri: &str,
    rect: Rect,
) -> Option<Action> {
    let locale = app.locale;
    let palette = app.palette;
    let saved = app.is_saved(uri).unwrap_or(false);
    let tooltip = match (row, saved) {
        (Suggestion::Track(_), false) => gettext(locale, "Save to Liked Songs"),
        (Suggestion::Track(_), true) => gettext(locale, "Remove from Liked Songs"),
        (Suggestion::Artist(_), false) => crate::i18n::pgettext(locale, "artist", "Follow"),
        (Suggestion::Artist(_), true) => crate::i18n::pgettext(locale, "artist", "Unfollow"),
        (_, false) => gettext(locale, "Add to Your Library"),
        (_, true) => gettext(locale, "Remove from Your Library"),
    };
    let (icon, color, hover) = if saved {
        (Icon::CircleCheck, palette.accent, palette.accent_hover)
    } else {
        (Icon::CirclePlus, palette.secondary, palette.text)
    };
    let area = Rect::from_min_max(pos2(rect.right() - SAVE_WIDTH, rect.top()), rect.max);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("search-dropdown-save", uri))
            .max_rect(area)
            .layout(egui::Layout::centered_and_justified(
                egui::Direction::LeftToRight,
            )),
    );
    theme::icon_button(&mut child, icon, 18.0, color, hover, &tooltip)
        .clicked()
        .then(|| Action::ToggleSaved(uri.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::Page as ResultPage;

    fn page<T: Default>(items: Vec<T>) -> Option<ResultPage<T>> {
        Some(ResultPage {
            items,
            ..ResultPage::default()
        })
    }

    fn artist(name: &str) -> Artist {
        Artist {
            id: name.to_lowercase(),
            name: name.into(),
            ..Artist::default()
        }
    }

    fn track(name: &str) -> Track {
        Track {
            name: name.into(),
            uri: format!("spotify:track:{name}"),
            ..Track::default()
        }
    }

    fn results() -> SearchResults {
        SearchResults {
            tracks: page(vec![track("a"), track("b"), track("c"), track("d")]),
            artists: page(vec![artist("Bonobo")]),
            albums: page(vec![Album {
                id: "migration".into(),
                name: "Migration".into(),
                ..Album::default()
            }]),
            ..SearchResults::default()
        }
    }

    #[test]
    fn the_list_comes_in_once_and_at_once_under_reduced_motion() {
        assert_eq!(arrived(0.0, ARRIVE_S), 0.0);
        let half = arrived(ARRIVE_S / 2.0, ARRIVE_S);
        assert!((half - 0.5).abs() < 1e-3, "{half}");
        assert_eq!(arrived(1.0, ARRIVE_S), 1.0);
        assert_eq!(arrived(0.0, 0.0), 1.0, "no time under Reduce Motion");
        // Closing forgets the arrival, so the next opening has its own.
        let mut state = DropdownState {
            open: true,
            since: Some(1.0),
            ..DropdownState::default()
        };
        state.close();
        assert_eq!(state.since, None);
    }

    #[test]
    fn an_empty_field_offers_recent_searches() {
        let history: Vec<String> = (0..9).map(|n| n.to_string()).collect();
        let rows = suggestions("  ", &history, Some(&results()));
        assert_eq!(rows.len(), RECENT_ROWS);
        assert_eq!(rows[0], Suggestion::Recent("0".into()));
    }

    #[test]
    fn a_query_leads_with_the_row_that_searches_for_it() {
        let rows = suggestions(" bon ", &[], None);
        assert_eq!(rows, [Suggestion::SearchFor("bon".into())]);
        assert!(matches!(rows[0].action(), Action::Search(q) if q == "bon"));
    }

    #[test]
    fn an_artist_named_as_typed_comes_before_songs() {
        let rows = suggestions("bonobo", &[], Some(&results()));
        assert!(matches!(&rows[1], Suggestion::Artist(a) if a.name == "Bonobo"));
        assert!(matches!(&rows[2], Suggestion::Track(_)));
        let rows = suggestions("bon", &[], Some(&results()));
        assert!(matches!(&rows[1], Suggestion::Track(_)));
        // Three songs, then the artist and the album.
        assert!(matches!(&rows[4], Suggestion::Artist(_)));
        assert!(matches!(&rows[5], Suggestion::Album(_)));
        assert_eq!(rows.len(), 6);
    }

    #[test]
    fn a_song_plays_on_its_own_and_pages_open() {
        assert!(matches!(
            Suggestion::Track(Box::new(track("a"))).action(),
            Action::PlayUris { uris, index: 0 } if uris == ["spotify:track:a"]
        ));
        assert!(matches!(
            Suggestion::Artist(artist("Bonobo")).action(),
            Action::Open(Page::Artist(id)) if id == "bonobo"
        ));
    }
}
