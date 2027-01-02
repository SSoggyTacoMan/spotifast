//! The Search page.

use std::sync::Arc;

use egui::{Align, CornerRadius, Layout, Rect, Sense, Vec2, pos2, vec2};

use crate::api::models::{Artist, ArtistRef, PlayableItem, SearchResults, pick_image};
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, Loadable, Page, RowContext, SearchFilter};
use crate::theme::{self, Icon};

use super::widgets::{self, TrackRow};

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    if app.search.committed.is_empty() && app.search.typed_at.is_none() {
        recent(app, ui);
        return;
    }
    ui.add_space(4.0);
    let labels: Vec<_> = SearchFilter::ALL
        .iter()
        .map(|f| (*f, f.label(app.locale)))
        .collect();
    let options: Vec<(SearchFilter, &str)> = labels
        .iter()
        .map(|(filter, label)| (*filter, label.as_ref()))
        .collect();
    if let Some(filter) = widgets::chips(ui, &palette, &options, app.search.filter) {
        app.actions.push(Action::SetSearchFilter(filter));
    }
    ui.add_space(12.0);
    let pending = app.search.catalogue_pending || app.search.playlists_pending;
    // Nothing to show yet: bars hold the page's shape, so it never sits
    // empty. That includes an empty answer from one half of a split search
    // while the other half is still on its way. Once some results are up,
    // each section still to come holds its own place.
    let waiting = match &app.search.results {
        Loadable::Loading | Loadable::NotLoaded => true,
        Loadable::Loaded(results) => pending && results.is_empty(),
        Loadable::Failed(_) => false,
    };
    if let Some(error) = app.search.error.clone() {
        // Nothing came at all, or only some of it is missing.
        if waiting
            || app
                .search
                .results
                .get()
                .is_some_and(|results| !results.is_empty())
        {
            widgets::error_row(ui, app, &error, None);
        } else {
            widgets::error_state(ui, app, &error, None);
        }
    }
    if waiting {
        let results = app.search.results.get().cloned().unwrap_or_default();
        match app.search.filter {
            SearchFilter::All => all(app, ui, &results),
            filter => awaited_kind(app, ui, filter),
        }
        return;
    }
    let results = match &app.search.results {
        Loadable::Loaded(results) => results.clone(),
        Loadable::Loading | Loadable::NotLoaded => return,
        Loadable::Failed(error) => {
            let error = error.clone();
            if app.search.error.is_none() {
                widgets::error_state(ui, app, &error, None);
            }
            return;
        }
    };
    if results.is_empty() && app.search.error.is_some() {
        return;
    }
    if results.is_empty() {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            // Translators: {query} is the text the user searched for.
            &gettext(app.locale, "No results for “{query}”")
                .replace("{query}", &app.search.committed),
            &gettext(app.locale, "Check the spelling, or try fewer words."),
        );
        return;
    }
    match app.search.filter {
        SearchFilter::All => all(app, ui, &results),
        // The other half answered first; this kind is still on its way.
        filter if kind_missing(&results, filter) && awaited(app, filter) => {
            awaited_kind(app, ui, filter);
        }
        SearchFilter::Songs => songs(app, ui, &results, usize::MAX),
        SearchFilter::Artists => artists_grid(app, ui, &results),
        SearchFilter::Albums => albums_grid(app, ui, &results),
        SearchFilter::Playlists => playlists_grid(app, ui, &results),
        SearchFilter::Podcasts => shows_grid(app, ui, &results),
        SearchFilter::Episodes => episodes(app, ui, &results, usize::MAX),
    }
    if app.search.filter != SearchFilter::All {
        // Spotify answers a personal app ten of each kind at a time; a page
        // filtered to one kind continues as it scrolls, as library lists do.
        let can_load = app.can_load_more_search().is_some();
        widgets::load_more_when_near_end(ui, app, Page::Search, can_load);
    }
}

/// Whether `filter`'s kind of result can still arrive: a split search reads
/// playlists and the rest of the catalogue apart.
fn awaited(app: &App, filter: SearchFilter) -> bool {
    if app.search.results.get().is_none() {
        return true;
    }
    match filter {
        SearchFilter::Playlists => app.search.playlists_pending,
        _ => app.search.catalogue_pending,
    }
}

/// Whether nothing has answered yet for `filter`'s kind.
fn kind_missing(results: &SearchResults, filter: SearchFilter) -> bool {
    match filter {
        SearchFilter::All => false,
        SearchFilter::Songs => results.tracks.is_none(),
        SearchFilter::Artists => results.artists.is_none(),
        SearchFilter::Albums => results.albums.is_none(),
        SearchFilter::Playlists => results.playlists.is_none(),
        SearchFilter::Podcasts => results.shows.is_none(),
        SearchFilter::Episodes => results.episodes.is_none(),
    }
}

/// A page of one kind of result, before any has arrived.
fn awaited_kind(app: &App, ui: &mut egui::Ui, filter: SearchFilter) {
    let palette = app.palette;
    match filter {
        SearchFilter::All | SearchFilter::Songs => {
            theme::section_title(ui, &palette, &gettext(app.locale, "Songs"));
            ui.add_space(4.0);
            awaited_songs(app, ui, 8, false);
        }
        SearchFilter::Episodes => awaited_episodes(app, ui, 6),
        SearchFilter::Artists
        | SearchFilter::Albums
        | SearchFilter::Playlists
        | SearchFilter::Podcasts => {
            let round = filter == SearchFilter::Artists;
            let count = widgets::awaited_cards(ui, 0);
            widgets::grid(ui, |ui| {
                widgets::skeleton_cards(ui, &palette, app.locale, count, round);
            });
        }
    }
}

/// Songs on their way: the page's full rows, or the `compact` ones beside
/// the top result.
fn awaited_songs(app: &App, ui: &mut egui::Ui, count: usize, compact: bool) {
    let parts = widgets::SongParts {
        cover: true,
        album: !compact,
        compact,
        ..Default::default()
    };
    let gap = ui.spacing().item_spacing.y;
    let response = widgets::skeleton_songs(ui, &app.palette, count, parts, gap);
    widgets::loading_label(&response, app.locale);
}

fn awaited_episodes(app: &App, ui: &mut egui::Ui, count: usize) {
    let gap = ui.spacing().item_spacing.y;
    let response = super::show::skeleton_episodes(ui, &app.palette, count, gap);
    widgets::loading_label(&response, app.locale);
}

/// The cards that follow a grid's `shown` ones while its next page loads.
fn awaited_more(app: &App, ui: &egui::Ui, shown: usize) -> usize {
    if app.search.more.is_some() {
        widgets::awaited_cards(ui, shown)
    } else {
        0
    }
}

/// A shelf of cards on their way, under the heading it will have.
fn awaited_shelf(app: &App, ui: &mut egui::Ui, id: &str, title: &str, round: bool) {
    widgets::shelf(ui, &app.palette, app.locale, id, title, |ui| {
        widgets::skeleton_cards(ui, &app.palette, app.locale, 7, round);
    });
}

/// The top result's card, before there is a result to put in it.
fn awaited_top_result(app: &App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let size = vec2(ui.available_width(), TOP_RESULT_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    widgets::loading_label(&response, app.locale);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(theme::RADIUS), palette.surface);
    let skeleton = widgets::Skeleton::of(ui, &palette);
    let image = Rect::from_min_size(rect.min + vec2(20.0, 20.0), Vec2::splat(TOP_RESULT_ART));
    skeleton.bar(&painter, image, 6.0);
    let room = (rect.width() - 40.0).max(0.0);
    let top = image.bottom() + 12.0;
    skeleton.line(&painter, image.left(), top + 16.0, room * 0.6, 18.0);
    skeleton.line(&painter, image.left(), top + 46.0, room * 0.4, 9.0);
}

fn recent(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.add_space(6.0);
    if !app.network_reachable && app.settings.search_history.is_empty() {
        widgets::empty_state(
            ui,
            &palette,
            Icon::WifiOff,
            &gettext(app.locale, "You're offline"),
            &gettext(
                app.locale,
                "Connect to the internet to search songs, artists, and playlists.",
            ),
        );
        return;
    }
    if app.settings.search_history.is_empty() {
        widgets::empty_state(
            ui,
            &palette,
            Icon::Search,
            &gettext(app.locale, "Search Spotify"),
            &gettext(
                app.locale,
                "Find songs, artists, albums, playlists, and podcasts.",
            ),
        );
        return;
    }
    theme::section_title(ui, &palette, &gettext(app.locale, "Recent searches"));
    ui.add_space(6.0);
    let history = app.settings.search_history.clone();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for query in &history {
            let (response, forget) = theme::soft_button_dismiss(ui, &palette, Icon::Clock, query);
            if forget {
                app.actions.push(Action::ForgetSearch(query.clone()));
            } else if response.clicked() {
                app.actions.push(Action::Search(query.clone()));
            }
        }
    });
}

fn all(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let locale = app.locale;
    let query = app.search.committed.to_lowercase();
    let top_artist = results
        .artists
        .as_ref()
        .and_then(|page| page.items.first())
        .filter(|artist| {
            artist.name.to_lowercase() == query
                || results.tracks.as_ref().is_none_or(|t| t.items.is_empty())
        });
    let top_art = app.art_px(TOP_RESULT_ART);
    let wide = ui.available_width() > 720.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 24.0;
        let top_width = if wide {
            (ui.available_width() * 0.36).clamp(240.0, 380.0)
        } else {
            ui.available_width()
        };
        ui.vertical(|ui| {
            ui.set_width(top_width);
            theme::section_title(ui, &palette, &gettext(locale, "Top result"));
            ui.add_space(4.0);
            if let Some(artist) = top_artist {
                top_result(
                    app,
                    ui,
                    pick_image(&artist.images, top_art),
                    &artist.name,
                    TopResultSubtitle::Text(&gettext(locale, "Artist")),
                    true,
                    Some(artist.uri.clone()),
                    Page::Artist(artist.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None);
                    },
                );
            } else if let Some(track) = results.tracks.as_ref().and_then(|page| page.items.first())
            {
                let page = track
                    .album
                    .as_ref()
                    .map(|album| Page::Album(album.id.clone()))
                    .unwrap_or(Page::Search);
                top_result(
                    app,
                    ui,
                    track.image(top_art),
                    &track.name,
                    TopResultSubtitle::SongArtists(&track.artists),
                    false,
                    Some(track.uri.clone()),
                    page,
                    |ui, app| {
                        widgets::item_menu(
                            ui,
                            app,
                            &PlayableItem::Track(track.clone()),
                            None,
                            None,
                        );
                    },
                );
            } else if let Some(album) = results.albums.as_ref().and_then(|page| page.items.first())
            {
                top_result(
                    app,
                    ui,
                    pick_image(&album.images, top_art),
                    &album.name,
                    TopResultSubtitle::Text(
                        // Translators: {artists} is the album's artist names.
                        &gettext(locale, "Album • {artists}").replace(
                            "{artists}",
                            &crate::api::models::join_names(
                                album.artists.iter().map(|a| a.name.as_str()),
                            ),
                        ),
                    ),
                    false,
                    Some(album.uri.clone()),
                    Page::Album(album.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &album.uri, &album.name, None);
                    },
                );
            } else if let Some(playlist) = results
                .playlists
                .as_ref()
                .and_then(|page| page.items.first())
            {
                top_result(
                    app,
                    ui,
                    pick_image(&playlist.images, top_art),
                    &playlist.name,
                    TopResultSubtitle::Text(
                        // Translators: {owner} is the name of the playlist's owner.
                        &gettext(locale, "Playlist • {owner}")
                            .replace("{owner}", playlist.owner_name()),
                    ),
                    false,
                    Some(playlist.uri.clone()),
                    Page::Playlist(playlist.id.clone()),
                    |ui, app| {
                        let owned = app.user_id().is_some_and(|id| playlist.owned_by(id));
                        widgets::context_menu_items(
                            ui,
                            app,
                            &playlist.uri,
                            &playlist.name,
                            owned.then_some(playlist),
                        );
                    },
                );
            } else if let Some(show) = results.shows.as_ref().and_then(|page| page.items.first()) {
                top_result(
                    app,
                    ui,
                    pick_image(&show.images, top_art),
                    &show.name,
                    TopResultSubtitle::Text(
                        // Translators: {publisher} is the podcast's publisher.
                        &gettext(locale, "Podcast • {publisher}")
                            .replace("{publisher}", &show.publisher),
                    ),
                    false,
                    Some(show.uri.clone()),
                    Page::Show(show.id.clone()),
                    |ui, app| {
                        widgets::context_menu_items(ui, app, &show.uri, &show.name, None);
                    },
                );
            } else if awaited(app, SearchFilter::All) || awaited(app, SearchFilter::Playlists) {
                awaited_top_result(app, ui);
            }
        });
        if wide {
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                songs(app, ui, results, 4);
            });
        }
    });
    if !wide {
        ui.add_space(12.0);
        songs(app, ui, results, 4);
    }
    ui.add_space(8.0);
    shelf_artists(app, ui, results);
    shelf_albums(app, ui, results);
    shelf_playlists(app, ui, results);
    shelf_shows(app, ui, results);
    if results
        .episodes
        .as_ref()
        .is_some_and(|page| !page.items.is_empty())
    {
        theme::section_title(ui, &palette, &gettext(locale, "Episodes"));
        ui.add_space(4.0);
        episodes(app, ui, results, 4);
    }
}

enum TopResultSubtitle<'a> {
    Text(&'a str),
    SongArtists(&'a [ArtistRef]),
}

/// The top result's cover size.
const TOP_RESULT_ART: f32 = 96.0;
const TOP_RESULT_HEIGHT: f32 = 232.0;

#[allow(clippy::too_many_arguments)]
fn top_result(
    app: &mut App,
    ui: &mut egui::Ui,
    image: Option<&str>,
    title: &str,
    subtitle: TopResultSubtitle<'_>,
    round: bool,
    play_uri: Option<String>,
    page: Page,
    menu: impl FnOnce(&mut fastframe_ui::MenuUi<'_>, &mut App),
) {
    let palette = app.palette;
    let mut subtitle_clicked = false;
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), TOP_RESULT_HEIGHT),
        Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), title));
    if ui.is_rect_visible(rect) {
        // Focus lights the card too, and keeps it lit as Tab moves on to its
        // play button, as on the other cards.
        let play_id = response.id.with("play");
        let hovered = ui.rect_contains_pointer(rect)
            || response.has_focus()
            || response.lost_focus()
            || ui.memory(|memory| memory.has_focus(play_id));
        let lit = crate::motion::fade(ui, response.id, hovered);
        let fill = crate::motion::mix(palette.surface, palette.surface_hover, lit);
        ui.painter()
            .rect_filled(rect, CornerRadius::same(theme::RADIUS), fill);
        let image_rect =
            Rect::from_min_size(rect.min + vec2(20.0, 20.0), Vec2::splat(TOP_RESULT_ART));
        widgets::paint_shadow(ui, &palette, image_rect, if round { 48.0 } else { 6.0 });
        widgets::paint_cover(
            ui,
            &palette,
            image,
            image_rect,
            if round { 48.0 } else { 6.0 },
            if round { Icon::User } else { Icon::Music },
            Some(app.backend.art()),
        );
        let text_clip = Rect::from_min_max(
            pos2(rect.left() + 20.0, image_rect.bottom() + 12.0),
            pos2(rect.right() - 20.0, rect.bottom()),
        );
        let painter = ui.painter().with_clip_rect(text_clip);
        crate::bidi::paint_line(
            &painter,
            text_clip.left(),
            text_clip.right(),
            text_clip.top() + 16.0,
            title,
            theme::bold(26.0),
            palette.text,
        );
        match subtitle {
            TopResultSubtitle::SongArtists(artists) => {
                let subtitle_rect = Rect::from_min_max(
                    pos2(text_clip.left(), text_clip.top() + 36.0),
                    pos2(text_clip.right(), text_clip.top() + 56.0),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(subtitle_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                child.set_clip_rect(subtitle_rect.intersect(ui.clip_rect()));
                child.spacing_mut().item_spacing.x = 0.0;
                theme::text(
                    &mut child,
                    // Translators: Precedes the song's artist names, which follow as links.
                    gettext(app.locale, "Song • ").as_ref(),
                    theme::regular(13.5),
                    palette.secondary,
                );
                subtitle_clicked = widgets::artist_links(
                    &mut child,
                    app,
                    artists,
                    theme::regular(13.5),
                    palette.secondary,
                );
            }
            TopResultSubtitle::Text(subtitle) => {
                crate::bidi::paint_line(
                    &painter,
                    text_clip.left(),
                    text_clip.right(),
                    text_clip.top() + 46.0,
                    subtitle,
                    theme::regular(13.5),
                    palette.secondary,
                );
            }
        }
        if lit > 0.0
            && let Some(uri) = &play_uri
        {
            let button = Rect::from_center_size(
                pos2(
                    rect.right() - 44.0,
                    rect.bottom() - 44.0 + 8.0 * (1.0 - lit),
                ),
                Vec2::splat(48.0),
            );
            // It comes up into its place, faded as one with the card.
            let opacity = ui.opacity();
            ui.multiply_opacity(lit);
            let play = theme::circle_button_in_cell(
                ui,
                play_id,
                button,
                Icon::PlayFilled,
                48.0,
                palette.accent,
                palette.accent_hover,
                palette.on_accent,
                &gettext(app.locale, "Play"),
            );
            ui.set_opacity(opacity);
            if play.clicked() {
                if uri.starts_with("spotify:track:") {
                    app.actions.push(Action::PlayUris {
                        uris: vec![uri.clone()],
                        index: 0,
                    });
                } else {
                    app.actions.push(Action::PlayContext {
                        uri: uri.clone(),
                        offset_uri: None,
                        offset_index: None,
                    });
                }
            }
        }
    }
    if response.clicked() && !subtitle_clicked && page != Page::Search {
        app.actions.push(Action::Open(page));
    }
    super::held::Menu::new().show_context(&response, |ui| menu(ui, app));
}

fn songs(app: &mut App, ui: &mut egui::Ui, results: &SearchResults, limit: usize) {
    let palette = app.palette;
    let Some(page) = &results.tracks else {
        if awaited(app, SearchFilter::Songs) {
            theme::section_title(ui, &palette, &gettext(app.locale, "Songs"));
            ui.add_space(4.0);
            awaited_songs(app, ui, limit.min(8), limit != usize::MAX);
        }
        return;
    };
    if page.items.is_empty() {
        return;
    }
    theme::section_title(ui, &palette, &gettext(app.locale, "Songs"));
    ui.add_space(4.0);
    let items: Vec<PlayableItem> = page
        .items
        .iter()
        .cloned()
        .map(PlayableItem::Track)
        .collect();
    for (index, item) in items.iter().take(limit).enumerate() {
        // A search result plays on its own, and Spotify continues with what
        // follows it (autoplay), as the Spotify apps do; the other results are
        // not a queue. A one-song list loads as that song's own context.
        let context = RowContext::Uris(Arc::from([item.uri().to_string()]));
        widgets::track_row(
            ui,
            app,
            TrackRow {
                index,
                number: None,
                item,
                context: &context,
                show_cover: true,
                show_album: limit == usize::MAX,
                added_at: None,
                added_by: None,
                added_by_id: None,
                show_added_by: false,
                show_plays: false,
                compact: limit != usize::MAX,
                thin: false,
                shift: 0.0,
                picked: false,
                picked_songs: &[],
                picked_positions: &[],
                position: None,
                occurrence: None,
            },
        );
    }
    if limit == usize::MAX && app.search.more.is_some() {
        awaited_songs(app, ui, 3, false);
    }
}

fn artist_card(app: &mut App, ui: &mut egui::Ui, artist: &Artist) {
    let context_here = app.playing_context_uri().as_deref() == Some(artist.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px(widgets::CARD_ART);
    let card = widgets::card(
        ui,
        app,
        pick_image(&artist.images, card_art),
        &artist.name,
        &gettext(app.locale, "Artist"),
        widgets::CardCover::portrait(playing_here),
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: artist.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Artist(artist.id.clone())));
    }
    super::held::Menu::new()
        .id(ui.make_persistent_id(("search-artist-menu", &artist.uri)))
        .show_context(&card.response, |ui| {
            widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None);
        });
}

fn shelf_artists(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.artists else {
        if awaited(app, SearchFilter::Artists) {
            let title = gettext(app.locale, "Artists");
            awaited_shelf(app, ui, "search-artists", &title, true);
        }
        return;
    };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        app.locale,
        "search-artists",
        &gettext(app.locale, "Artists"),
        |ui| {
            for artist in &page.items {
                artist_card(app, ui, artist);
            }
        },
    );
}

fn artists_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.artists else { return };
    let more = awaited_more(app, ui, page.items.len());
    widgets::grid(ui, |ui| {
        for artist in &page.items {
            artist_card(app, ui, artist);
        }
        widgets::skeleton_cards(ui, &app.palette, app.locale, more, true);
    });
}

fn album_card(app: &mut App, ui: &mut egui::Ui, album: &crate::api::models::Album) {
    let subtitle = format!(
        "{} • {}",
        album.year().unwrap_or(""),
        crate::api::models::join_names(album.artists.iter().map(|a| a.name.as_str()))
    );
    let context_here = app.playing_context_uri().as_deref() == Some(album.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px(widgets::CARD_ART);
    let card = widgets::card(
        ui,
        app,
        pick_image(&album.images, card_art),
        &album.name,
        subtitle.trim_start_matches(" • "),
        widgets::CardCover::square(playing_here),
    );
    widgets::set_album_drag(
        ui.ctx(),
        &card.response,
        &album.uri,
        &album.name,
        pick_image(&album.images, card_art),
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: album.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Album(album.id.clone())));
    }
    super::held::Menu::new()
        .id(ui.make_persistent_id(("search-album-menu", &album.uri)))
        .show_context(&card.response, |ui| {
            widgets::context_menu_items(ui, app, &album.uri, &album.name, None);
        });
}

fn shelf_albums(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.albums else {
        if awaited(app, SearchFilter::Albums) {
            let title = gettext(app.locale, "Albums");
            awaited_shelf(app, ui, "search-albums", &title, false);
        }
        return;
    };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        app.locale,
        "search-albums",
        &gettext(app.locale, "Albums"),
        |ui| {
            for album in &page.items {
                album_card(app, ui, album);
            }
        },
    );
}

fn albums_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.albums else { return };
    let more = awaited_more(app, ui, page.items.len());
    widgets::grid(ui, |ui| {
        for album in &page.items {
            album_card(app, ui, album);
        }
        widgets::skeleton_cards(ui, &app.palette, app.locale, more, false);
    });
}

fn playlist_card(app: &mut App, ui: &mut egui::Ui, playlist: &crate::api::models::Playlist) {
    let context_here = app.playing_context_uri().as_deref() == Some(playlist.uri.as_str());
    let playing_here = context_here && app.believed_playing();
    let card_art = app.art_px(widgets::CARD_ART);
    let card = widgets::card(
        ui,
        app,
        pick_image(&playlist.images, card_art),
        &playlist.name,
        // Translators: {owner} is the name of the playlist's owner.
        &gettext(app.locale, "By {owner}").replace("{owner}", playlist.owner_name()),
        widgets::CardCover::square(playing_here),
    );
    if card.play {
        if context_here {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayContext {
                uri: playlist.uri.clone(),
                offset_uri: None,
                offset_index: None,
            });
        }
    }
    if card.clicked {
        app.actions
            .push(Action::Open(Page::Playlist(playlist.id.clone())));
    }
    super::held::Menu::new()
        .id(ui.make_persistent_id(("search-playlist-menu", &playlist.uri)))
        .show_context(&card.response, |ui| {
            let owned = app.user_id().is_some_and(|id| playlist.owned_by(id));
            widgets::context_menu_items(
                ui,
                app,
                &playlist.uri,
                &playlist.name,
                owned.then_some(playlist),
            );
        });
}

fn shelf_playlists(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.playlists else {
        if awaited(app, SearchFilter::Playlists) {
            let title = gettext(app.locale, "Playlists");
            awaited_shelf(app, ui, "search-playlists", &title, false);
        }
        return;
    };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        app.locale,
        "search-playlists",
        &gettext(app.locale, "Playlists"),
        |ui| {
            for playlist in &page.items {
                playlist_card(app, ui, playlist);
            }
        },
    );
}

fn playlists_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.playlists else {
        return;
    };
    let more = awaited_more(app, ui, page.items.len());
    widgets::grid(ui, |ui| {
        for playlist in &page.items {
            playlist_card(app, ui, playlist);
        }
        widgets::skeleton_cards(ui, &app.palette, app.locale, more, false);
    });
}

fn show_card(app: &mut App, ui: &mut egui::Ui, show: &crate::api::models::Show) {
    let card_art = app.art_px(widgets::CARD_ART);
    let card = widgets::card(
        ui,
        app,
        pick_image(&show.images, card_art),
        &show.name,
        &show.publisher,
        widgets::CardCover::default(),
    );
    if card.clicked {
        app.actions.push(Action::Open(Page::Show(show.id.clone())));
    }
    super::held::Menu::new()
        .id(ui.make_persistent_id(("search-show-menu", &show.uri)))
        .show_context(&card.response, |ui| {
            widgets::context_menu_items(ui, app, &show.uri, &show.name, None);
        });
}

fn shelf_shows(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let palette = app.palette;
    let Some(page) = &results.shows else { return };
    if page.items.is_empty() {
        return;
    }
    widgets::shelf(
        ui,
        &palette,
        app.locale,
        "search-shows",
        &gettext(app.locale, "Podcasts"),
        |ui| {
            for show in &page.items {
                show_card(app, ui, show);
            }
        },
    );
}

fn shows_grid(app: &mut App, ui: &mut egui::Ui, results: &SearchResults) {
    let Some(page) = &results.shows else { return };
    let more = awaited_more(app, ui, page.items.len());
    widgets::grid(ui, |ui| {
        for show in &page.items {
            show_card(app, ui, show);
        }
        widgets::skeleton_cards(ui, &app.palette, app.locale, more, false);
    });
}

fn episodes(app: &mut App, ui: &mut egui::Ui, results: &SearchResults, limit: usize) {
    let Some(page) = &results.episodes else {
        return;
    };
    for episode in page.items.iter().take(limit) {
        super::show::episode_row(app, ui, episode, None);
    }
    if limit == usize::MAX && app.search.more.is_some() {
        awaited_episodes(app, ui, 2);
    }
}

#[allow(dead_code)]
fn align_right(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}
