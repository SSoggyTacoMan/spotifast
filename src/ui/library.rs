//! Full-page library grids: albums, artists, podcasts, episodes.

use std::borrow::Cow;

use crate::api::models::{join_names, pick_image};
use crate::app::App;
use crate::i18n::{Locale, gettext};
use crate::model::{Action, Page};
use crate::theme::{self, Icon};

use super::widgets;

/// What an empty shelf says, on its page and in the sidebar: a title and a
/// line about what fills it.
pub(super) fn empty_lines(locale: Locale, page: &Page) -> (Cow<'static, str>, Cow<'static, str>) {
    match page {
        Page::Albums => (
            gettext(locale, "No saved albums"),
            gettext(locale, "Saved albums appear here."),
        ),
        Page::Artists => (
            gettext(locale, "No followed artists"),
            gettext(locale, "Followed artists appear here."),
        ),
        Page::Podcasts => (
            gettext(locale, "No podcasts yet"),
            gettext(locale, "Followed podcasts appear here."),
        ),
        _ => (
            gettext(locale, "No saved episodes"),
            gettext(locale, "Saved episodes appear here."),
        ),
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui, page: Page) {
    let palette = app.palette;
    ui.add_space(8.0);
    let locale = app.locale;
    let title = match page {
        Page::Albums => gettext(locale, "Albums"),
        Page::Artists => gettext(locale, "Artists"),
        Page::Podcasts => gettext(locale, "Podcasts"),
        _ => gettext(locale, "Episodes"),
    };
    let (empty_title, empty_body) = empty_lines(locale, &page);
    theme::text(ui, title.as_ref(), theme::bold(28.0), palette.text);
    ui.add_space(14.0);
    match page {
        Page::Albums => {
            let card_height = widgets::card_row_height(ui);
            let count = app.library.albums.items.len();
            let card_art = app.art_px(widgets::CARD_ART);
            widgets::warm_card_covers(ui, app, count, card_height, |index| {
                let album = &app.library.albums.items.get(index)?.album;
                pick_image(&album.images, card_art).map(str::to_owned)
            });
            let cards = count + awaited(app, ui, app.library.albums.loading, count);
            widgets::virtual_wrapped_cards(ui, cards, card_height, |ui, index| {
                if index >= count {
                    let card = widgets::skeleton_card(ui, &palette, index, false, card_height);
                    if index == count {
                        widgets::loading_label(&card, locale);
                    }
                    return;
                }
                let album = app.library.albums.items[index].album.clone();
                let id = album.id.clone();
                let uri = album.uri.clone();
                let subtitle = join_names(album.artists.iter().map(|artist| artist.name.as_str()));
                let context_here = app.playing_context_uri().as_deref() == Some(uri.as_str());
                let playing_here = context_here && app.believed_playing();
                let card = widgets::card(
                    ui,
                    app,
                    pick_image(&album.images, card_art),
                    &album.name,
                    &subtitle,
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
                            uri,
                            offset_uri: None,
                            offset_index: None,
                        });
                    }
                }
                if card.clicked {
                    app.actions.push(Action::Open(Page::Album(id)));
                }
                super::held::Menu::new()
                    .id(ui.make_persistent_id(("library-album-menu", &album.uri)))
                    .show_context(&card.response, |ui| {
                        widgets::context_menu_items(ui, app, &album.uri, &album.name, None)
                    });
            });
            let list = &app.library.albums;
            let (loading, error, can_load, empty) = (
                list.loading,
                list.error.clone(),
                list.can_load_more(),
                list.items.is_empty() && list.loaded_once,
            );
            footer(
                app,
                ui,
                page,
                loading,
                error,
                can_load,
                empty,
                &empty_title,
                &empty_body,
                Icon::Disc,
            );
        }
        Page::Artists => {
            let card_height = widgets::card_row_height(ui);
            let count = app.library.artists.items.len();
            let artist_label = gettext(locale, "Artist");
            let card_art = app.art_px(widgets::CARD_ART);
            widgets::warm_card_covers(ui, app, count, card_height, |index| {
                let artist = app.library.artists.items.get(index)?;
                pick_image(&artist.images, card_art).map(str::to_owned)
            });
            let cards = count + awaited(app, ui, app.library.artists.loading, count);
            widgets::virtual_wrapped_cards(ui, cards, card_height, |ui, index| {
                if index >= count {
                    let card = widgets::skeleton_card(ui, &palette, index, true, card_height);
                    if index == count {
                        widgets::loading_label(&card, locale);
                    }
                    return;
                }
                let artist = app.library.artists.items[index].clone();
                let id = artist.id.clone();
                let uri = artist.uri.clone();
                let context_here = app.playing_context_uri().as_deref() == Some(uri.as_str());
                let playing_here = context_here && app.believed_playing();
                let card = widgets::card(
                    ui,
                    app,
                    pick_image(&artist.images, card_art),
                    &artist.name,
                    &artist_label,
                    widgets::CardCover::portrait(playing_here),
                );
                if card.play {
                    if context_here {
                        app.actions.push(Action::TogglePlay);
                    } else {
                        app.actions.push(Action::PlayContext {
                            uri,
                            offset_uri: None,
                            offset_index: None,
                        });
                    }
                }
                if card.clicked {
                    app.actions.push(Action::Open(Page::Artist(id)));
                }
                super::held::Menu::new()
                    .id(ui.make_persistent_id(("library-artist-menu", &artist.uri)))
                    .show_context(&card.response, |ui| {
                        widgets::context_menu_items(ui, app, &artist.uri, &artist.name, None)
                    });
            });
            let list = &app.library.artists;
            let (loading, error, can_load, empty) = (
                list.loading,
                list.error.clone(),
                list.can_load_more(),
                list.items.is_empty() && list.loaded_once,
            );
            footer(
                app,
                ui,
                page,
                loading,
                error,
                can_load,
                empty,
                &empty_title,
                &empty_body,
                Icon::Users,
            );
        }
        Page::Podcasts => {
            let card_height = widgets::card_row_height(ui);
            let count = app.library.shows.items.len();
            let card_art = app.art_px(widgets::CARD_ART);
            widgets::warm_card_covers(ui, app, count, card_height, |index| {
                let show = &app.library.shows.items.get(index)?.show;
                pick_image(&show.images, card_art).map(str::to_owned)
            });
            let cards = count + awaited(app, ui, app.library.shows.loading, count);
            widgets::virtual_wrapped_cards(ui, cards, card_height, |ui, index| {
                if index >= count {
                    let card = widgets::skeleton_card(ui, &palette, index, false, card_height);
                    if index == count {
                        widgets::loading_label(&card, locale);
                    }
                    return;
                }
                let show = app.library.shows.items[index].show.clone();
                let id = show.id.clone();
                let card = widgets::card(
                    ui,
                    app,
                    pick_image(&show.images, card_art),
                    &show.name,
                    &show.publisher,
                    widgets::CardCover::default(),
                );
                if card.clicked {
                    app.actions.push(Action::Open(Page::Show(id)));
                }
                super::held::Menu::new()
                    .id(ui.make_persistent_id(("library-show-menu", &show.uri)))
                    .show_context(&card.response, |ui| {
                        widgets::context_menu_items(ui, app, &show.uri, &show.name, None)
                    });
            });
            let list = &app.library.shows;
            let (loading, error, can_load, empty) = (
                list.loading,
                list.error.clone(),
                list.can_load_more(),
                list.items.is_empty() && list.loaded_once,
            );
            footer(
                app,
                ui,
                page,
                loading,
                error,
                can_load,
                empty,
                &empty_title,
                &empty_body,
                Icon::Mic,
            );
        }
        _ => {
            widgets::virtual_rows(
                ui,
                app.library.episodes.items.len(),
                super::show::EPISODE_ROW_HEIGHT,
                |ui, index| {
                    let Some(episode) = app
                        .library
                        .episodes
                        .items
                        .get(index)
                        .map(|saved| saved.episode.clone())
                    else {
                        return;
                    };
                    super::show::episode_row(app, ui, &episode, None);
                },
            );
            let shown = app.library.episodes.items.len();
            if awaited(app, ui, app.library.episodes.loading, shown) > 0 {
                let rows = if shown == 0 { 6 } else { 2 };
                let response = super::show::skeleton_episodes(ui, &palette, rows, 0.0);
                widgets::loading_label(&response, locale);
            }
            let list = &app.library.episodes;
            let (loading, error, can_load, empty) = (
                list.loading,
                list.error.clone(),
                list.can_load_more(),
                list.items.is_empty() && list.loaded_once,
            );
            footer(
                app,
                ui,
                page,
                loading,
                error,
                can_load,
                empty,
                &empty_title,
                &empty_body,
                Icon::Bookmark,
            );
        }
    }
}

/// How many placeholder cards follow the `shown` ones while the next page
/// of the list loads. Offline nothing is on its way.
fn awaited(app: &App, ui: &egui::Ui, loading: bool, shown: usize) -> usize {
    if loading && app.network_reachable {
        widgets::awaited_cards(ui, shown)
    } else {
        0
    }
}

#[allow(clippy::too_many_arguments)]
fn footer(
    app: &mut App,
    ui: &mut egui::Ui,
    page: Page,
    loading: bool,
    error: Option<String>,
    can_load: bool,
    empty: bool,
    empty_title: &str,
    empty_body: &str,
    icon: Icon,
) {
    let palette = app.palette;
    if !app.network_reachable && empty {
        widgets::empty_state(
            ui,
            &palette,
            Icon::WifiOff,
            &gettext(app.locale, "You're offline"),
            &gettext(
                app.locale,
                "RustiSpot will reconnect automatically when your connection returns.",
            ),
        );
        return;
    }
    let failed = error.is_some();
    if let Some(error) = error {
        if empty {
            widgets::error_state(ui, app, &error, Some(page.clone()));
        } else {
            widgets::error_row(ui, app, &error, Some(page.clone()));
        }
    }
    if empty && !loading && !failed {
        widgets::empty_state(ui, &palette, icon, empty_title, empty_body);
    }
    widgets::load_more_when_near_end(ui, app, page, can_load && !loading);
}
