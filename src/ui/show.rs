//! Podcast pages and episode rows.

use std::sync::Arc;

use egui::{CornerRadius, Layout, Rect, Sense, UiBuilder, Vec2, pos2, vec2};

use crate::api::models::{Episode, PlayableItem, Show, pick_image};
use crate::app::App;
use crate::i18n::{gettext, ngettext};
use crate::model::{Action, Loadable, Page, RowContext};
use crate::theme::{self, Icon, Palette};
use crate::util;

use super::collection::{Hero, HeroArt, hero, hero_images, refresh_menu_item};
use super::widgets;

pub const EPISODE_ROW_HEIGHT: f32 = 128.0;
/// The cover of an episode row.
const EPISODE_ART: f32 = 96.0;

pub fn show(app: &mut App, ui: &mut egui::Ui, id: &str) {
    if !app.show_pages.contains_key(id) {
        app.ensure_loaded(Page::Show(id.to_string()));
    }
    let Some(page) = app.show_pages.remove(id) else {
        return;
    };
    let preview = super::loading_preview(ui.ctx(), id, &page.show, || app.known_show(id).cloned());
    let palette = app.palette;
    let locale = app.locale;
    match &page.show {
        Loadable::Loaded(show) => {
            show_hero(app, ui, show, preview.as_deref());
            show_actions(
                app,
                ui,
                show,
                page.episodes.items.first(),
                page.episodes.loading,
            );
            show_about(app, ui, show);
            theme::section_title(ui, &palette, &gettext(locale, "All episodes"));
            ui.add_space(6.0);
            let episodes = &page.episodes.items;
            let show_image = pick_image(&show.images, app.art_px(EPISODE_ART));
            if episodes.is_empty() && !app.network_reachable {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::WifiOff,
                    &gettext(locale, "You're offline"),
                    &gettext(
                        locale,
                        "RustiSpot will reconnect automatically when your connection returns.",
                    ),
                );
            } else if episodes.is_empty()
                && page.episodes.loaded_once
                && !page.episodes.loading
                && page.episodes.error.is_none()
                && !page.episodes.can_load_more()
            {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::Mic,
                    &gettext(locale, "No episodes yet"),
                    &gettext(locale, "New episodes appear here."),
                );
            } else {
                let render_episodes = |ui: &mut egui::Ui, app: &mut App| {
                    let mut arriving =
                        super::rows_arrival::begin(ui.ctx(), &Page::Show(id.to_string()));
                    widgets::virtual_rows(ui, episodes.len(), EPISODE_ROW_HEIGHT, |ui, index| {
                        let row = arriving.row(ui, index);
                        episode_row(app, ui, &episodes[index], show_image);
                        if let Some(row) = row {
                            row.end(ui);
                        }
                    });
                    arriving.end(ui.ctx());
                };
                if !app.network_reachable {
                    ui.add_enabled_ui(false, |ui| {
                        ui.multiply_opacity(0.55);
                        render_episodes(ui, app);
                    });
                } else {
                    render_episodes(ui, app);
                }
                if page.episodes.loading {
                    let count = if episodes.is_empty() { 6 } else { 2 };
                    let response = skeleton_episodes(ui, &palette, count, 0.0);
                    widgets::loading_label(&response, locale);
                }
                if let Some(error) = &page.episodes.error {
                    let error = error.clone();
                    widgets::error_row(ui, app, &error, Some(Page::Show(id.to_string())));
                }
                widgets::load_more_when_near_end(
                    ui,
                    app,
                    Page::Show(id.to_string()),
                    page.episodes.can_load_more(),
                );
            }
        }
        Loadable::Loading | Loadable::NotLoaded => {
            if let Some(show) = &preview {
                show_hero(app, ui, show, None);
            } else {
                ui.add_space(40.0);
            }
            if !app.network_reachable {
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
            } else {
                if let Some(show) = &preview {
                    ui.add_enabled_ui(false, |ui| {
                        show_actions(app, ui, show, None, true);
                    });
                    show_about(app, ui, show);
                }
                theme::section_title(ui, &palette, &gettext(locale, "All episodes"));
                ui.add_space(6.0);
                let response = skeleton_episodes(ui, &palette, 6, 0.0);
                widgets::loading_label(&response, locale);
            }
        }
        Loadable::Failed(error) => {
            let error = error.clone();
            if let Some(show) = &preview {
                show_hero(app, ui, show, None);
            } else {
                ui.add_space(40.0);
            }
            if !app.network_reachable
                || error.contains("network error")
                || error.contains("Network connection error")
            {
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
            } else {
                if let Some(show) = &preview {
                    ui.add_enabled_ui(false, |ui| {
                        show_actions(app, ui, show, None, true);
                    });
                }
                widgets::error_state(ui, app, &error, Some(Page::Show(id.to_string())));
            }
        }
    }
    app.show_pages.insert(id.to_string(), page);
}

fn show_hero(app: &mut App, ui: &mut egui::Ui, show: &Show, preview: Option<&Show>) {
    let locale = app.locale;
    let mut byline = vec![(show.publisher.clone(), None)];
    if let Some(total) = show.total_episodes {
        byline.push((
            ngettext(
                locale,
                // Translators: {count} is the number of episodes of a podcast.
                "{count} episode",
                "{count} episodes",
                total,
            )
            .replace("{count}", &total.to_string()),
            None,
        ));
    }
    let images = hero_images(
        &show.images,
        preview.map(|show| show.images.as_slice()),
        false,
        HeroArt::of(app),
    );
    hero(
        app,
        ui,
        Hero {
            images,
            album_uri: None,
            liked: false,
            kind: gettext(locale, "Podcast"),
            title: &show.name,
            description: None,
            byline,
            byline_tooltip: None,
            avatar: None,
            round: false,
        },
    );
}

/// What the podcast says about itself, when it says anything.
fn show_about(app: &App, ui: &mut egui::Ui, show: &Show) {
    let palette = app.palette;
    if !show.description.is_empty() {
        theme::section_title(ui, &palette, &gettext(app.locale, "About"));
        ui.add_space(4.0);
        let description = util::strip_html(&show.description);
        let galley = crate::bidi::layout(
            ui.painter(),
            &description,
            theme::regular(13.5),
            palette.secondary,
            ui.available_width(),
            usize::MAX,
            None,
        );
        ui.add(egui::Label::new(galley));
        ui.add_space(16.0);
    }
}

fn show_actions(
    app: &mut App,
    ui: &mut egui::Ui,
    show: &Show,
    latest: Option<&Episode>,
    refreshing: bool,
) {
    let palette = app.palette;
    let locale = app.locale;
    let saved = app.is_saved(&show.uri).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 18.0;
        if let Some(latest) = latest {
            if app.play_pending(&latest.uri) {
                theme::circle_spinner(
                    ui,
                    56.0,
                    palette.accent,
                    palette.on_accent,
                    &gettext(locale, "Starting…"),
                );
            } else if theme::circle_button(
                ui,
                Icon::PlayFilled,
                56.0,
                palette.accent,
                palette.accent_hover,
                palette.on_accent,
                &gettext(locale, "Play latest episode"),
            )
            .clicked()
            {
                app.actions.push(Action::PlayEpisode {
                    uri: latest.uri.clone(),
                    resume_ms: latest.resume_ms(),
                });
            }
        }
        let (icon, color, tooltip) = if saved {
            (
                Icon::CircleCheck,
                palette.accent,
                gettext(locale, "Remove from Your Library"),
            )
        } else {
            (
                Icon::CirclePlus,
                palette.secondary,
                gettext(locale, "Follow podcast"),
            )
        };
        if theme::icon_button(ui, icon, 26.0, color, palette.text, &tooltip).clicked() {
            app.actions.push(Action::ToggleSaved(show.uri.clone()));
        }
        let more = theme::icon_button(
            ui,
            Icon::Ellipsis,
            26.0,
            palette.secondary,
            palette.text,
            &gettext(locale, "More"),
        );
        fastframe_ui::Menu::new().show(&more, |ui| {
            widgets::context_menu_items(ui, app, &show.uri, &show.name, None);
            if app.network_reachable {
                widgets::menu_separator(ui, &palette);
                refresh_menu_item(app, ui, &Page::Show(show.id.clone()), refreshing);
            }
        });
    });
    ui.add_space(16.0);
}

/// Placeholder episodes, `gap` apart, with bars where [`episode_row`] puts
/// the cover, the title, the description, the play button and the date.
/// The caller names the region with [`widgets::loading_label`].
pub fn skeleton_episodes(
    ui: &mut egui::Ui,
    palette: &Palette,
    count: usize,
    gap: f32,
) -> egui::Response {
    widgets::skeleton_list(
        ui,
        palette,
        count,
        EPISODE_ROW_HEIGHT,
        gap,
        |skeleton, painter, index, rect| {
            let inner = rect.shrink2(vec2(12.0, 12.0));
            let cover = Rect::from_min_size(inner.min, Vec2::splat(EPISODE_ART));
            skeleton.bar(painter, cover, 6.0);
            let left = cover.right() + 16.0;
            let room = (inner.right() - 40.0 - left).max(0.0);
            let title = room.min(520.0) * widgets::skeleton_share(index, 0);
            skeleton.line(painter, left, inner.top() + 10.0, title, 11.0);
            skeleton.line(painter, left, inner.top() + 34.0, room, 8.0);
            let last = room * widgets::skeleton_share(index + 1, 0);
            skeleton.line(painter, left, inner.top() + 51.0, last, 8.0);
            let footer = inner.bottom() - 16.0;
            let play = Rect::from_center_size(pos2(left + 16.0, footer), Vec2::splat(32.0));
            skeleton.bar(painter, play, 16.0);
            let date = (room - 44.0).clamp(0.0, 120.0);
            skeleton.line(painter, play.right() + 12.0, footer, date, 8.0);
        },
    )
}

/// One episode with its description, date, length, and progress.
pub fn episode_row(
    app: &mut App,
    ui: &mut egui::Ui,
    episode: &Episode,
    fallback_image: Option<&str>,
) {
    let palette = app.palette;
    let locale = app.locale;
    // The row takes the pointer's double-click and right-click only; its Play
    // and More buttons are what the keyboard reaches.
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), EPISODE_ROW_HEIGHT), Sense::CLICK);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let hovered = ui.rect_contains_pointer(rect);
    let lit = crate::motion::fade(ui, response.id, hovered);
    if lit > 0.0 {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .surface_hover
                .gamma_multiply(if palette.dark { 0.7 } else { 1.0 } * lit),
        );
    }
    let inner = rect.shrink2(vec2(12.0, 12.0));
    let cover_rect = Rect::from_min_size(inner.min, Vec2::splat(EPISODE_ART));
    let image = pick_image(&episode.images, app.art_px(EPISODE_ART)).or(fallback_image);
    widgets::paint_cover(
        ui,
        &palette,
        image,
        cover_rect,
        6.0,
        Icon::Mic,
        Some(app.backend.art()),
    );
    let text_left = cover_rect.right() + 16.0;
    let text_rect = Rect::from_min_max(
        pos2(text_left, inner.top()),
        pos2(inner.right() - 40.0, inner.bottom()),
    );
    let painter = ui.painter().with_clip_rect(text_rect);
    let mut now_owned = None;
    let now_playing = app.frame_now_or_owned(&mut now_owned);
    let is_current = now_playing.is_some_and(|now| now.uri == episode.uri);
    // Only the podcast's paying subscribers can play it (#1361).
    let locked = app.is_subscriber_only(&episode.uri);
    let title_color = if is_current {
        palette.accent
    } else if locked {
        palette.secondary
    } else {
        palette.text
    };
    crate::bidi::paint_line(
        &painter,
        text_left,
        text_rect.right(),
        text_rect.top() + 10.0,
        &episode.name,
        theme::semibold(15.0),
        title_color,
    );
    let description = util::strip_html(&episode.description);
    let description_galley = crate::bidi::layout(
        ui.painter(),
        &description,
        theme::regular(12.5),
        palette.secondary,
        text_rect.width(),
        2,
        None,
    );
    let description_rect = Rect::from_min_size(
        pos2(text_left, text_rect.top() + 26.0),
        vec2(text_rect.width(), 34.0),
    );
    ui.painter().with_clip_rect(description_rect).galley(
        crate::bidi::galley_pos(description_rect, &description_galley),
        description_galley,
        palette.secondary,
    );

    // Footer: play, date, duration, progress.
    let footer_y = inner.bottom() - 16.0;
    let button = Rect::from_center_size(pos2(text_left + 16.0, footer_y), Vec2::splat(32.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(button)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let playing_here = is_current && now_playing.is_some_and(|now| now.playing);
    let icon = if playing_here {
        Icon::PauseFilled
    } else {
        Icon::PlayFilled
    };
    if locked && !is_current {
        let (lock, response) = child.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
        Icon::Lock.image(palette.secondary, 16.0).paint_at(
            &child,
            Rect::from_center_size(lock.center(), Vec2::splat(16.0)),
        );
        response.on_hover_text(gettext(locale, "Only for the podcast's subscribers"));
    } else if app.play_pending(&episode.uri) {
        theme::circle_spinner(
            &mut child,
            32.0,
            palette.text,
            palette.window,
            &gettext(locale, "Starting…"),
        );
    } else if theme::circle_button(
        &mut child,
        icon,
        32.0,
        palette.text,
        palette.text_hover(),
        palette.window,
        &gettext(locale, "Play"),
    )
    .clicked()
    {
        if is_current {
            app.actions.push(Action::TogglePlay);
        } else {
            app.actions.push(Action::PlayEpisode {
                uri: episode.uri.clone(),
                resume_ms: episode.resume_ms(),
            });
        }
    }
    let mut meta = Vec::new();
    if let Some(date) = &episode.release_date {
        meta.push(util::format_date(app.locale, date));
    }
    let resume = episode.resume_point.as_ref();
    let remaining = resume
        .filter(|resume| !resume.fully_played && resume.resume_position_ms > 0)
        .map(|resume| {
            episode
                .duration_ms
                .saturating_sub(resume.resume_position_ms)
        });
    match remaining {
        Some(left) => meta.push(
            // Translators: {duration} is the time left in an episode, such as "12 min".
            gettext(locale, "{duration} left")
                .replace("{duration}", &util::format_episode_ms(app.locale, left)),
        ),
        None => meta.push(util::format_episode_ms(app.locale, episode.duration_ms)),
    }
    // The footer ends before the More button, however narrow the row is.
    let more_rect = Rect::from_center_size(pos2(inner.right() - 16.0, footer_y), Vec2::splat(32.0));
    let footer_right = more_rect.left() - 8.0;
    let meta_left = button.right() + 12.0;
    let mut meta_job = egui::text::LayoutJob::simple_singleline(
        meta.join(" • "),
        theme::regular(12.5),
        palette.secondary,
    );
    meta_job.wrap =
        egui::text::TextWrapping::truncate_at_width((footer_right - meta_left).max(0.0));
    let meta_galley = ui.painter().layout_job(meta_job);
    let meta_pos = pos2(meta_left, footer_y - meta_galley.size().y / 2.0);
    ui.painter()
        .galley(meta_pos, meta_galley.clone(), palette.secondary);
    let x = meta_pos.x + meta_galley.size().x + 10.0;
    let room = footer_right - x;
    if let Some(resume) = resume {
        if resume.fully_played && room >= 16.0 {
            let check = Rect::from_center_size(pos2(x + 8.0, footer_y), Vec2::splat(14.0));
            Icon::CircleCheck
                .image(palette.accent, 14.0)
                .paint_at(ui, check);
            let played = ui.painter().layout_no_wrap(
                gettext(locale, "Played").into_owned(),
                theme::regular(12.0),
                palette.secondary,
            );
            // The check alone still says it where the word does not fit.
            if 20.0 + played.size().x <= room {
                let at = pos2(x + 20.0, footer_y - played.size().y / 2.0);
                ui.painter().galley(at, played, palette.secondary);
            }
        } else if !resume.fully_played
            && resume.resume_position_ms > 0
            && episode.duration_ms > 0
            && room >= 24.0
        {
            let bar = Rect::from_min_size(pos2(x, footer_y - 2.0), vec2(room.min(72.0), 4.0));
            ui.painter().rect_filled(bar, 2.0, palette.surface_active);
            let fraction = resume.resume_position_ms as f32 / episode.duration_ms as f32;
            let filled =
                Rect::from_min_size(bar.min, vec2(bar.width() * fraction.clamp(0.0, 1.0), 4.0));
            ui.painter().rect_filled(filled, 2.0, palette.accent);
        }
    }
    // More menu.
    let mut more_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(more_rect)
            .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
    );
    let more = theme::icon_button(
        &mut more_ui,
        Icon::Ellipsis,
        18.0,
        palette.secondary,
        palette.text,
        &gettext(locale, "More"),
    );
    let item = PlayableItem::Episode(episode.clone());
    fastframe_ui::Menu::new().show(&more, |ui| widgets::item_menu(ui, app, &item, None, None));
    super::held::Menu::new().show_context(&response, |ui| {
        widgets::item_menu(ui, app, &item, None, None)
    });
    if response.double_clicked() {
        app.actions.push(Action::PlayEpisode {
            uri: episode.uri.clone(),
            resume_ms: episode.resume_ms(),
        });
    }
    let _ = RowContext::Uris(Arc::from([]));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> App {
        let root = std::env::temp_dir().join(format!(
            "rustispot-show-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        App::new(
            &crate::backend::Waker::default(),
            crate::paths::AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            crate::settings::Settings::default(),
            crate::app::AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        )
    }

    /// A narrow row's progress bar stops short of the More button, and a
    /// wide one draws it whole.
    #[test]
    fn a_narrow_episode_row_keeps_its_progress_clear_of_more() {
        let episode = Episode {
            name: "Tides".into(),
            duration_ms: 50 * 60_000,
            release_date: Some("2026-02-02".into()),
            resume_point: Some(crate::api::models::ResumePoint {
                fully_played: false,
                resume_position_ms: 15 * 60_000,
            }),
            ..Episode::default()
        };
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = test_app();
        // The row's width, and its progress bar's track if it draws one.
        let mut bar = |width: f32| {
            let mut row = Rect::NOTHING;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 520.0))),
                    ..Default::default()
                },
                |ui| {
                    ui.allocate_ui(vec2(width, EPISODE_ROW_HEIGHT), |ui| {
                        ui.set_width(width);
                        row = ui.max_rect();
                        episode_row(&mut app, ui, &episode, None);
                    });
                },
            );
            output.textures_delta.clear();
            let surface = app.palette.surface_active;
            let track = output
                .shapes
                .iter()
                .find_map(|clipped| match &clipped.shape {
                    egui::epaint::Shape::Rect(shape)
                        if shape.fill == surface && shape.rect.height() == 4.0 =>
                    {
                        Some(shape.rect)
                    }
                    _ => None,
                });
            (row, track)
        };
        let (_, wide) = bar(700.0);
        assert_eq!(wide.map(|track| track.width()), Some(72.0));
        for width in [420.0, 400.0, 380.0, 360.0, 300.0] {
            let (row, track) = bar(width);
            // 12 of padding, the 32 of More and 8 between.
            let limit = row.left() + width - 52.0;
            assert!(
                track.is_none_or(|track| track.right() <= limit),
                "at {width}: {track:?} past {limit}"
            );
        }
    }

    /// A podcast's More menu offers the playlist page's Refresh, which
    /// reloads the podcast, and reads Refreshing… while it loads.
    #[test]
    fn podcast_more_menu_refreshes_the_podcast() {
        let show = Show {
            id: "sh1".into(),
            uri: "spotify:show:sh1".into(),
            name: "Rework".into(),
            ..Show::default()
        };
        for refreshing in [false, true] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut app = test_app();
            let mut frame = |events| {
                app.actions.clear();
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(800.0, 520.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| show_actions(&mut app, ui, &show, None, refreshing),
                );
                output.textures_delta.clear();
                (
                    output.platform_output.accesskit_update.unwrap(),
                    std::mem::take(&mut app.actions),
                )
            };
            let locate = |tree: &egui::accesskit::TreeUpdate, label: &str| {
                let (_, node) = tree
                    .nodes
                    .iter()
                    .find(|(_, n)| n.label() == Some(label))
                    .unwrap_or_else(|| panic!("missing {label}"));
                let b = node.bounds().unwrap();
                (
                    node.is_disabled(),
                    pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32),
                )
            };
            let click = |pos| {
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]
            };
            frame(vec![]);
            let (closed, _) = frame(vec![]);
            let (_, more) = locate(&closed, "More");
            frame(click(more));
            let (open, _) = frame(vec![]);
            if refreshing {
                let (disabled, _) = locate(&open, "Refreshing…");
                assert!(disabled, "no second refresh while one loads");
                continue;
            }
            let (disabled, refresh) = locate(&open, "Refresh");
            assert!(!disabled);
            let (_, actions) = frame(click(refresh));
            assert!(
                actions
                    .iter()
                    .any(|action| matches!(action, Action::Reload(Page::Show(id)) if id == "sh1")),
                "Refresh reloads the podcast: {actions:?}"
            );
        }
    }
}
