//! The words of the playing track: Spicy Lyrics Mobile's renderer, in the
//! Now Playing panel's card, the Lyrics view and full screen.

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, UiBuilder, pos2, vec2,
};

use crate::app::App;
use crate::i18n::gettext;
use crate::lyrics::Lyrics;
use crate::model::{Action, Loadable};
use crate::theme::{self, Icon};

use super::topbar;
use super::widgets;

mod animator;
mod backdrop;
mod bloom;
mod canvas_cover;
mod gpu;
#[cfg(any(debug_assertions, feature = "demo"))]
mod hud;
mod layout;
mod motion;
mod scroll;
mod settings_window;
mod stage;
mod timeline;

/// Shows the lyrics frame-time readout in a demo build, for performance work.
#[cfg(feature = "demo")]
pub fn enable_frame_hud() {
    hud::enable();
}

#[cfg(test)]
pub use stage::drawn;

/// Draws the lyrics settings window while it is open.
pub fn settings_window(app: &mut App, ctx: &egui::Context) {
    settings_window::show(app, ctx);
}

/// Frees the lyrics renderer's graphics objects while its window's context is
/// current.
pub(crate) fn release_gpu(ctx: &egui::Context, gl: &eframe::glow::Context) {
    gpu::release(ctx, gl);
}

/// What the lyrics view shows instead of words, when it has none.
enum Missing {
    Nothing,
    Loading,
    Offline,
    Failed(String),
    None,
    Instrumental,
}

fn shown_lyrics(app: &App) -> Result<Lyrics, Missing> {
    if app.now_playing().is_none() {
        return Err(Missing::Nothing);
    }
    match &app.lyrics {
        Loadable::NotLoaded | Loadable::Loading if !app.network_reachable => Err(Missing::Offline),
        Loadable::NotLoaded | Loadable::Loading => Err(Missing::Loading),
        Loadable::Failed(_) if !app.network_reachable => Err(Missing::Offline),
        Loadable::Failed(error) => Err(Missing::Failed(error.clone())),
        Loadable::Loaded(None) => Err(Missing::None),
        Loadable::Loaded(Some(lyrics)) if lyrics.instrumental || lyrics.lines.is_empty() => {
            Err(Missing::Instrumental)
        }
        Loadable::Loaded(Some(lyrics)) => Ok(lyrics.clone()),
    }
}

fn missing(app: &mut App, ui: &mut egui::Ui, why: Missing) {
    let palette = theme::Palette::dark();
    let locale = app.locale;
    match why {
        Missing::Nothing => widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(locale, "Nothing playing"),
            &gettext(locale, "Play a song to see its lyrics."),
        ),
        Missing::Loading => loading_skeleton(ui, &palette, locale),
        Missing::Offline => widgets::empty_state(
            ui,
            &palette,
            Icon::WifiOff,
            &gettext(locale, "You're offline"),
            &gettext(
                locale,
                "Spotifast will reconnect automatically when your connection returns.",
            ),
        ),
        Missing::Failed(error) => {
            let message = gettext(
                locale,
                // Translators: Keep {error} unchanged. It is the original failure detail.
                "Couldn't fetch the lyrics: {error}",
            )
            .replace("{error}", &error);
            ui.add_space(8.0);
            theme::text(ui, message, theme::regular(13.0), palette.secondary);
            ui.add_space(8.0);
            if theme::pill_button(ui, &palette, &gettext(locale, "Try again"), false).clicked() {
                app.actions.push(Action::RetryLyrics);
            }
        }
        Missing::None => widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(locale, "No lyrics"),
            &gettext(locale, "No lyrics found for this track."),
        ),
        Missing::Instrumental => widgets::empty_state(
            ui,
            &palette,
            Icon::Music,
            &gettext(locale, "Instrumental"),
            &gettext(locale, "No timed lyrics for this track."),
        ),
    }
}

/// The loading skeleton: ragged placeholder lines under the spinner,
/// softly pulsing, filling the height the words will use so the card never
/// sits empty while it waits. The bars are the width of wrapped lyric rows.
fn loading_skeleton(ui: &mut egui::Ui, palette: &theme::Palette, locale: crate::i18n::Locale) {
    widgets::loading_row(ui, palette, locale);
    let rect = ui.available_rect_before_wrap();
    if rect.width() < 40.0 || rect.height() < 40.0 {
        return;
    }
    let now = ui.input(|input| input.time) as f32;
    let pulse = 0.5 + 0.5 * (now * 2.2).sin();
    let color = Color32::from_white_alpha((26.0 + 14.0 * pulse).round() as u8);
    let widths = [0.86, 0.61, 0.93, 0.74, 0.57, 0.82, 0.49, 0.68, 0.78, 0.54];
    let bar_h = (rect.width() * 0.05).clamp(12.0, 26.0);
    let gap = bar_h * 0.9;
    let mut top = rect.top() + 12.0;
    let mut index = 0;
    while top + bar_h <= rect.bottom() - 4.0 {
        let bar = Rect::from_min_size(
            pos2(rect.left() + 8.0, top),
            vec2((rect.width() - 16.0) * widths[index % widths.len()], bar_h),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same((bar_h * 0.45) as u8), color);
        top += bar_h + gap;
        index += 1;
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(50));
}

/// The lyric size for a view `width` points wide: Spicy's
/// `clamp(1.85rem, 7cqw, 3.5rem)`, times the Lyrics Size setting.
fn lyric_size(app: &App, width: f32) -> f32 {
    layout::base_font(timeline::Kind::Syllable, width) * app.settings.lyrics_font_size as f32
        / 100.0
}

/// The lyrics with their credits, painted into `rect`.
fn lyrics_view(app: &mut App, ui: &mut egui::Ui, rect: Rect, id: &str, look: stage::Look) {
    let lyrics = match shown_lyrics(app) {
        Ok(lyrics) => lyrics,
        Err(why) => {
            let mut inner = ui.new_child(
                UiBuilder::new().max_rect(rect.shrink2(vec2(look.pad_left.min(24.0), 16.0))),
            );
            missing(app, &mut inner, why);
            return;
        }
    };
    let clip = ui.clip_rect().intersect(rect);
    let mut view = ui.new_child(UiBuilder::new().max_rect(rect));
    view.set_clip_rect(clip);
    #[cfg(any(debug_assertions, feature = "demo"))]
    let started = std::time::Instant::now();
    let shown = stage::show(app, &mut view, rect, id, &lyrics, look);
    #[cfg(any(debug_assertions, feature = "demo"))]
    {
        hud::frame(ui.ctx(), started.elapsed());
        hud::paint(ui, rect);
    }
    if app.settings.lyrics_show_credits
        && let Some(footer) = shown.footer
        && footer.top() < rect.bottom()
    {
        let palette = theme::Palette::dark();
        let position_ms = app.now_playing().map_or(0, |now| now.position_ms);
        let mut credits = view.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_min_size(footer.min, vec2(footer.width(), 400.0)))
                .layout(Layout::top_down(Align::Min)),
        );
        credits.set_clip_rect(clip);
        attribution(
            &mut credits,
            &lyrics,
            &palette,
            app.locale,
            position_ms,
            app.settings.lyrics_refined_credits,
            app.settings.lyrics_credits_follow_last_line,
        );
        stage::set_footer_height(ui.ctx(), id, credits.min_rect().height());
    }
}

/// A round, frosted button, as Spicy's view controls are.
fn view_control(ui: &mut egui::Ui, icon: Icon, size: f32, tooltip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let scale = if pressed {
        0.94
    } else if hovered {
        1.05
    } else {
        1.0
    };
    let radius = size * 0.5 * scale;
    let painter = ui.painter();
    painter.circle_filled(
        rect.center(),
        radius,
        Color32::from_white_alpha(if hovered { 31 } else { 20 }),
    );
    painter.circle_stroke(
        rect.center(),
        radius - 0.5,
        egui::Stroke::new(1.0, Color32::from_white_alpha(41)),
    );
    theme::paint_icon(
        ui,
        icon,
        Rect::from_center_size(rect.center(), vec2(18.0, 18.0) * scale),
        18.0 * scale,
        Color32::WHITE,
    );
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The words in Spicy Lyrics' frosted card, filling the rest of the Now Playing
/// panel.
fn lyrics_card(app: &mut App, ui: &mut egui::Ui, rest: f32) {
    let locale = app.locale;
    let width = ui.available_width();

    // The card: rgba(255,255,255,0.07), radius 8, the header's 38-point
    // controls, the words `rest` points tall.
    let card_top = ui.cursor().top();
    let rest = rest.max(120.0);
    let card = Rect::from_min_size(pos2(ui.max_rect().left(), card_top), vec2(width, rest));
    ui.advance_cursor_after_rect(card);
    ui.painter()
        .rect_filled(card, CornerRadius::same(8), Color32::from_white_alpha(18));
    let header = Rect::from_min_size(card.min + vec2(16.0, 8.0), vec2(card.width() - 32.0, 38.0));
    let mut title = ui.new_child(
        UiBuilder::new()
            .max_rect(header)
            .layout(Layout::left_to_right(Align::Center)),
    );
    theme::text(
        &mut title,
        gettext(locale, "Lyrics"),
        theme::bold(16.0),
        Color32::WHITE,
    );
    let mut buttons = ui.new_child(
        UiBuilder::new()
            .max_rect(header)
            .layout(Layout::right_to_left(Align::Center)),
    );
    buttons.spacing_mut().item_spacing.x = 4.0;
    let fullscreen = view_control(
        &mut buttons,
        Icon::Expand,
        38.0,
        &gettext(locale, "Full screen lyrics"),
    );
    let settings = view_control(
        &mut buttons,
        Icon::Settings,
        38.0,
        &gettext(locale, "Lyrics settings"),
    );
    lyrics_settings_popup(app, &settings);
    if fullscreen.clicked() {
        app.actions.push(Action::SetLyricsFullscreen(true));
    }
    let body = Rect::from_min_max(pos2(card.left(), header.bottom()), card.max);
    // The expanded card: clamp(1rem, 8cqw, 2.25rem) sides and lyrics of
    // clamp(2.2rem, 7.5cqw, 3.6rem), the line 26.7% down.
    let w = body.width();
    let side = (w * 0.08).clamp(16.0, 36.0);
    let size = (w * 0.075).clamp(35.2, 57.6) * app.settings.lyrics_font_size as f32 / 100.0;
    let look = stage::Look {
        font: size,
        pad_left: side,
        pad_right: side,
        anchor: stage::Anchor::Top(body.height() * 0.267),
        // A deep fade under the header, so the line above the sung one
        // dissolves instead of being cut off by it.
        mask: (6.0, 56.0),
        minimal: false,
        wheel: false,
    };
    let mut clipped = ui.new_child(UiBuilder::new().max_rect(body));
    clipped.set_clip_rect(body.intersect(ui.clip_rect()));
    lyrics_view(app, &mut clipped, body, "panel", look);
}

/// The gear opens the lyrics settings window.
fn lyrics_settings_popup(_app: &mut App, response: &egui::Response) {
    if response.clicked() {
        settings_window::open(&response.ctx);
    }
}

pub fn fullscreen(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(Color32::BLACK))
        .show(ui, |ui| {
            theme::apply_local(ui, &theme::Palette::dark());
            let rect = ui.max_rect();
            background(app, ui, rect);
            #[cfg(feature = "milkdrop")]
            if ui
                .interact(rect, ui.id().with("lyrics-backdrop"), Sense::click())
                .clicked()
            {
                app.actions.push(Action::ToggleLyricsMilkdrop);
            }
            fullscreen_page(app, ui, rect);
        });
}

/// The Now Playing panel, Spotify's: the song over Kawarp, the playing
/// context's name between a collapse button and the view buttons. Beside a
/// page the cover sits over the lyrics card; beside the Lyrics view, which
/// already shows the words, a Canvas fills the panel's top edge to edge, and
/// Next up and the artist follow under the song.
pub fn now_playing_side_panel(app: &mut App, ui: &mut egui::Ui) {
    let palette = theme::Palette::dark();
    let locale = app.locale;
    let fit = super::yielding_panel(
        ui.ctx(),
        "now-playing-panel",
        theme::SIDE_PANEL_MIN_WIDTH..=640.0,
        app.settings.lyrics_width,
        ui.available_width() - super::topbar::least_width(ui.ctx()),
    );
    let response = egui::Panel::right("now-playing-panel")
        .resizable(true)
        .default_size(app.settings.lyrics_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(Frame::new().fill(app.palette.window).inner_margin(Margin {
            left: 16 + PANEL_GAP as i8,
            right: 16,
            top: 12,
            bottom: 12,
        }))
        .show(ui, |ui| {
            theme::apply_local(ui, &palette);
            let outer = ui.max_rect().expand2(vec2(16.0, 12.0));
            let outer = Rect::from_min_max(outer.min - vec2(PANEL_GAP, 0.0), outer.max);
            // Spotify's seam: a black gap, then the panel as a rounded card.
            let back = Rect::from_min_max(outer.min + vec2(PANEL_GAP, 0.0), outer.max);
            let now = app.now_playing();
            if now.is_some() && app.settings.now_playing_background {
                styled_background(app, ui, back, (2.65, 0.6));
            } else {
                ui.painter().rect_filled(back, 0, app.palette.panel);
            }
            let card = !app.show_lyrics_panel;
            // The Canvas stage: the loop fills the panel's top, fading into
            // the backdrop under the song, with the header over it.
            let stage_shown = ui.ctx().animate_value_with_time(
                egui::Id::new("now-playing-canvas-stage"),
                if canvas_cover::ready(app, ui.ctx()) {
                    1.0
                } else {
                    0.0
                },
                0.35,
            );
            // Beside a page the lyrics card needs room under the song.
            let reach = if card { 0.5 } else { 0.72 };
            let stage_h = (back.width() * 16.0 / 9.0).min(back.height() * reach);
            let stage = Rect::from_min_size(back.min, vec2(back.width(), stage_h));
            if now.is_some() {
                let shapes = canvas_cover::stage_shapes(app, ui, stage, stage_shown, |_, y| {
                    1.0 - canvas_cover::smoothstep(0.6, 1.0, y)
                });
                if !shapes.is_empty() {
                    let painter = ui.painter().with_clip_rect(back);
                    painter.extend(shapes);
                    // A scrim keeps the header readable over a bright loop.
                    let scrim = Rect::from_min_size(stage.min, vec2(stage.width(), 96.0));
                    gradient(&painter, scrim, Color32::from_black_alpha(110), 0.0);
                }
            }
            let window_controls = super::window_controls_reservation(
                ui.ctx(),
                app.show_queue_panel || app.show_friends_panel,
                app.show_now_playing_panel,
                ui.available_width(),
            );
            ui.add_space(window_controls.now_playing_top);
            panel_header(app, ui, &palette, card);
            ui.add_space(12.0);
            let Some(now) = now else {
                widgets::empty_state(
                    ui,
                    &palette,
                    Icon::Music,
                    &gettext(locale, "Nothing playing"),
                    &gettext(locale, "Pick a song, album, or playlist"),
                );
                round_corners(
                    &ui.painter().with_clip_rect(outer),
                    back,
                    app.palette.window,
                );
                return;
            };
            let viewport = ui.available_height();
            let song_top = stage.bottom() - 64.0;
            // The column scrolls under its header: beside a page the lyrics
            // card fills the first screen with Next up and the artist under
            // it, and a tall Canvas never pushes Next up out of reach. egui's
            // edge fade paints a flat colour, which shows as a grey band over
            // Kawarp, so it is off here.
            ui.spacing_mut().scroll.fade.strength = 0.0;
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let top = ui.cursor().top();
                    let width = ui.available_width();
                    if card {
                        let side = width.min((viewport - 76.0 - 240.0).max(96.0));
                        song_block(app, ui, &now, &palette, side, stage_shown, song_top);
                        ui.add_space(14.0);
                        // A little of Next up peeks out under the card.
                        let used = ui.cursor().top() - top;
                        lyrics_card(app, ui, viewport - used - 28.0);
                    } else {
                        song_block(app, ui, &now, &palette, width, stage_shown, song_top);
                        if !now.album_name.is_empty() {
                            ui.add_space(4.0);
                            theme::text(
                                ui,
                                now.album_name.clone(),
                                theme::regular(12.0),
                                palette.secondary,
                            );
                        }
                    }
                    ui.add_space(18.0);
                    next_up_card(app, ui, &now, &palette, locale);
                    ui.add_space(12.0);
                    artist_card(app, ui, &now, &palette, locale);
                    ui.add_space(8.0);
                });
            round_corners(
                &ui.painter().with_clip_rect(outer),
                back,
                app.palette.window,
            );
        });
    let current_width = response.response.rect.width();
    if (app.settings.lyrics_width - current_width).abs() > 1.0
        && super::panel_width_chosen(ui.ctx(), "now-playing-panel", &fit)
    {
        app.settings.lyrics_width = current_width;
        app.actions.push(Action::SettingsChanged);
    }
}

/// The folded Now Playing panel: a thin strip at the window's edge with an
/// arrow pointing out, lit as the pointer comes near; a click unfolds it.
pub fn collapsed_now_playing_strip(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    // Spotify's folded panel: a sliver of its own background with an arrow
    // pointing out, opening a little under the pointer.
    let hover_id = egui::Id::new("now-playing-strip-lit");
    let lit = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(hover_id))
        .unwrap_or(0.0);
    egui::Panel::right("now-playing-strip")
        .exact_size(PANEL_GAP + 28.0 + 10.0 * lit)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(app.palette.window))
        .show(ui, |ui| {
            let outer = ui.max_rect();
            let strip = Rect::from_min_max(outer.min + vec2(PANEL_GAP, 0.0), outer.max);
            let response = ui
                .interact(strip, ui.id().with("unfold"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(gettext(app.locale, "Show Now Playing view"));
            let lit = ui.ctx().animate_bool_with_time(
                ui.id().with("unfold-lit"),
                response.hovered(),
                0.22,
            );
            ui.ctx().data_mut(|data| data.insert_temp(hover_id, lit));
            if app.settings.now_playing_background {
                styled_background(app, ui, strip, (2.65, 0.6));
                ui.painter().rect_filled(
                    strip,
                    0,
                    Color32::from_black_alpha((70.0 - 40.0 * lit) as u8),
                );
            } else {
                ui.painter().rect_filled(
                    strip,
                    0,
                    palette.surface.lerp_to_gamma(palette.surface_hover, lit),
                );
            }
            round_corners(&ui.painter().with_clip_rect(outer), strip, palette.window);
            theme::paint_icon(
                ui,
                Icon::ChevronLeft,
                Rect::from_center_size(strip.center() - vec2(3.0 * lit, 0.0), vec2(20.0, 20.0)),
                20.0,
                Color32::from_white_alpha((190.0 + 65.0 * lit) as u8),
            );
            if response.clicked() {
                app.actions.push(Action::ToggleNowPlayingPanel);
            }
        });
}

/// The song at the panel's top: the square cover `side` wide over the title,
/// or, as a Canvas fills the stage (`stage` of the way in), the title alone
/// where the loop fades out, at `song_top`.
fn song_block(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    palette: &theme::Palette,
    side: f32,
    stage: f32,
    song_top: f32,
) {
    let locale = app.locale;
    let art_side = side * (1.0 - stage);
    if art_side >= 1.0 {
        now_playing_cover(app, ui, now, palette, locale, side, art_side);
        return;
    }
    let header = ui.cursor().top();
    ui.add_space((song_top - header).max(0.0));
    let hit = Rect::from_min_max(
        pos2(ui.max_rect().left(), header),
        pos2(ui.max_rect().right(), ui.cursor().top()),
    );
    if ui
        .interact(hit, ui.id().with("now-playing-stage"), Sense::click())
        .on_hover_text(gettext(locale, "Double-click to play or pause"))
        .double_clicked()
    {
        app.actions.push(Action::TogglePlay);
    }
    song_row(app, ui, now, palette, locale);
}

/// The black gap between the page and the Now Playing panel.
const PANEL_GAP: f32 = 8.0;

/// Rounds `rect`'s corners by painting the black around them, so whatever
/// was drawn inside, the Kawarp and Canvas included, ends in a card.
fn round_corners(painter: &egui::Painter, rect: Rect, around: Color32) {
    const RADIUS: f32 = 10.0;
    const STEPS: usize = 8;
    let corners = [
        (rect.left_top(), vec2(1.0, 1.0)),
        (rect.right_top(), vec2(-1.0, 1.0)),
        (rect.left_bottom(), vec2(1.0, -1.0)),
        (rect.right_bottom(), vec2(-1.0, -1.0)),
    ];
    let mut mesh = egui::Mesh::default();
    for (corner, inward) in corners {
        let centre = corner + inward * RADIUS;
        let first = mesh.vertices.len() as u32;
        mesh.colored_vertex(corner, around);
        for step in 0..=STEPS {
            let angle = step as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            let arc = vec2(-angle.cos() * inward.x, -angle.sin() * inward.y) * RADIUS;
            mesh.colored_vertex(centre + arc, around);
        }
        for step in 0..STEPS as u32 {
            mesh.add_triangle(first, first + 1 + step, first + 2 + step);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// A vertical fade over `rect`, `top` at its top to `bottom_alpha` of it at
/// its bottom.
fn gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom_alpha: f32) {
    let mut mesh = egui::Mesh::default();
    let bottom = top.gamma_multiply(bottom_alpha);
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    painter.add(egui::Shape::mesh(mesh));
}

/// The panel's header, Spotify's: the collapse button on the left, the
/// playing context's name, then More and full screen on the right. Beside a
/// page the header's full screen button opens the Lyrics view; beside it,
/// full screen.
fn panel_header(app: &mut App, ui: &mut egui::Ui, palette: &theme::Palette, card: bool) {
    let locale = app.locale;
    let mut collapse = false;
    let mut expand = false;
    let name = app
        .playing_from()
        .map(|from| from.name)
        .unwrap_or_else(|| gettext(locale, "Now playing").to_string());
    egui::Sides::new().shrink_left().spacing(6.0).show(
        ui,
        |ui| {
            collapse = theme::icon_button(
                ui,
                Icon::PanelRightClose,
                20.0,
                palette.secondary,
                palette.text,
                &gettext(locale, "Hide Now Playing view"),
            )
            .clicked();
            ui.add(
                egui::Label::new(
                    egui::RichText::new(name)
                        .font(theme::bold(16.0))
                        .color(palette.text),
                )
                .truncate(),
            );
        },
        |ui| {
            let tip = if card {
                gettext(locale, "Expand Now Playing view")
            } else {
                gettext(locale, "Full screen lyrics")
            };
            expand = theme::icon_button(
                ui,
                Icon::Maximize,
                18.0,
                palette.secondary,
                palette.text,
                &tip,
            )
            .clicked();
            if let Some(item) = app.now_playing_item() {
                let more = theme::icon_button(
                    ui,
                    Icon::Ellipsis,
                    18.0,
                    palette.secondary,
                    palette.text,
                    &gettext(locale, "More"),
                );
                let context = app.editable_context_playlist();
                egui::Popup::menu(&more)
                    .frame(widgets::menu_frame(palette))
                    .show(|ui| {
                        widgets::item_menu(ui, app, &item, context.as_ref(), None);
                        widgets::menu_separator(ui, palette);
                        sleep_timer_menu(app, ui, palette);
                    });
            }
        },
    );
    if collapse {
        app.actions.push(Action::CollapseNowPlayingPanel);
    }
    if expand {
        app.actions.push(if card {
            Action::ToggleLyricsPanel
        } else {
            Action::SetLyricsFullscreen(true)
        });
    }
}

/// The sleep timer's choices, Spotify's mobile ones, with what is left of
/// a running one and a way to turn it off.
fn sleep_timer_menu(app: &mut App, ui: &mut egui::Ui, palette: &theme::Palette) {
    use crate::app::SleepTimer;
    let locale = app.locale;
    let now = std::time::Instant::now();
    let heading = match app.sleep_timer {
        Some(SleepTimer::At(at)) => gettext(locale, "Sleep timer: {minutes} min left").replace(
            "{minutes}",
            &at.saturating_duration_since(now)
                .as_secs()
                .div_ceil(60)
                .to_string(),
        ),
        Some(SleepTimer::Songs(1)) => gettext(locale, "Sleep timer: end of this song").to_string(),
        Some(SleepTimer::Songs(songs)) => gettext(locale, "Sleep timer: {songs} songs left")
            .replace("{songs}", &songs.to_string()),
        None => gettext(locale, "Sleep timer").to_string(),
    };
    ui.menu_button(heading, |ui| {
        theme::apply_local(ui, palette);
        let mut chosen = None;
        for minutes in [5, 10, 15, 30, 45, 60] {
            let label =
                gettext(locale, "{minutes} minutes").replace("{minutes}", &minutes.to_string());
            if widgets::menu_item(ui, palette, Some(Icon::Clock), &label) {
                chosen = Some(Some(SleepTimer::At(
                    now + std::time::Duration::from_secs(minutes * 60),
                )));
            }
        }
        if widgets::menu_item(
            ui,
            palette,
            Some(Icon::Music),
            &gettext(locale, "End of this song"),
        ) {
            chosen = Some(Some(SleepTimer::Songs(1)));
        }
        if widgets::menu_item(
            ui,
            palette,
            Some(Icon::ListMusic),
            &gettext(locale, "After 3 songs"),
        ) {
            chosen = Some(Some(SleepTimer::Songs(3)));
        }
        if app.sleep_timer.is_some()
            && widgets::menu_item(
                ui,
                palette,
                Some(Icon::X),
                &gettext(locale, "Turn off timer"),
            )
        {
            chosen = Some(None);
        }
        if let Some(timer) = chosen {
            app.actions.push(Action::SetSleepTimer(timer));
            ui.close();
        }
    });
}

/// How long the rest of the queue plays, Queue Time's sum of what is left of
/// the playing song and every song after it.
fn queue_time_left(app: &App) -> Option<u64> {
    let queue = app.queue.get()?;
    let now = app.now_playing()?;
    let rest = u64::from(now.duration_ms.saturating_sub(now.position_ms));
    let after: u64 = queue
        .queue
        .iter()
        .filter(|item| item.uri() != now.uri.as_str())
        .map(|item| u64::from(item.duration_ms()))
        .sum();
    (after > 0).then_some(rest + after)
}

/// A frosted card, the Spotify panel's own, holding `add`.
fn panel_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    Frame::new()
        .fill(Color32::from_white_alpha(18))
        .corner_radius(8)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// The next songs in a card, Spicy's Next Up rows: cover, title, artists
/// and length; a click plays the row, and the heading opens the queue.
fn next_up_card(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
) {
    if matches!(app.queue, Loadable::NotLoaded) {
        app.actions.push(Action::RefreshQueue);
    }
    let rows: Vec<(usize, crate::api::models::PlayableItem)> = app
        .queue
        .get()
        .map(|queue| {
            queue
                .queue
                .iter()
                .enumerate()
                .filter(|(_, item)| item.uri() != now.uri.as_str())
                .take(5)
                .map(|(index, item)| (index, item.clone()))
                .collect()
        })
        .unwrap_or_default();
    if rows.is_empty() {
        return;
    }
    panel_card(ui, |ui| {
        let mut open_queue = false;
        egui::Sides::new().show(
            ui,
            |ui| {
                theme::text(
                    ui,
                    gettext(locale, "Next up"),
                    theme::bold(15.0),
                    palette.text,
                );
            },
            |ui| {
                open_queue = theme::link(
                    ui,
                    gettext(locale, "Open queue"),
                    theme::semibold(12.0),
                    palette.secondary,
                )
                .clicked();
            },
        );
        if let Some(left) = queue_time_left(app) {
            theme::text(
                ui,
                gettext(locale, "{time} left in the queue")
                    .replace("{time}", &crate::util::format_total_ms(locale, left)),
                theme::regular(12.0),
                palette.secondary,
            );
        }
        if open_queue {
            app.actions.push(Action::ToggleQueuePanel);
        }
        ui.add_space(8.0);
        for (index, item) in rows {
            let height = 48.0;
            let (rect, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
            if response.hovered() {
                ui.painter().rect_filled(
                    rect.expand2(vec2(6.0, 0.0)),
                    6,
                    Color32::from_white_alpha(14),
                );
            }
            let art = Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(40.0, 40.0));
            widgets::paint_cover(
                ui,
                palette,
                app.item_image(&item, 64).as_deref(),
                art,
                4.0,
                Icon::Music,
                Some(app.backend.art()),
            );
            let length = crate::util::format_duration_ms(item.duration_ms());
            let length_w = 40.0;
            let text = Rect::from_min_max(
                pos2(art.right() + 10.0, rect.top() + 6.0),
                pos2(rect.right() - length_w, rect.bottom() - 6.0),
            );
            let mut words = ui.new_child(
                UiBuilder::new()
                    .max_rect(text)
                    .layout(Layout::top_down(Align::Min)),
            );
            words.spacing_mut().item_spacing.y = 1.0;
            words.add(
                egui::Label::new(
                    egui::RichText::new(item.name())
                        .font(theme::medium(13.5))
                        .color(palette.text),
                )
                .truncate()
                .selectable(false),
            );
            words.add(
                egui::Label::new(
                    egui::RichText::new(item.subtitle())
                        .font(theme::regular(12.0))
                        .color(palette.secondary),
                )
                .truncate()
                .selectable(false),
            );
            ui.painter().text(
                pos2(rect.right(), rect.center().y),
                egui::Align2::RIGHT_CENTER,
                length,
                theme::regular(12.0),
                palette.secondary,
            );
            let response = response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(gettext(locale, "Play"));
            if response.clicked() {
                app.actions.push(Action::PlayFromRow {
                    context: crate::model::RowContext::Queue,
                    uri: item.uri().to_string(),
                    index: index as u32,
                });
            }
        }
    });
}

/// The main artist, Spotify's About the artist card: the picture, the name
/// and monthly listeners; a click opens the artist.
fn artist_card(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
) {
    let Some(artist) = now.artists.first() else {
        return;
    };
    let Some(id) = artist.id.clone() else {
        return;
    };
    let uri = format!("spotify:artist:{id}");
    let picture = app
        .known_artist(&id)
        .or_else(|| app.artist_pages.get(&id).and_then(|page| page.artist.get()))
        .and_then(|artist| crate::api::models::pick_image(&artist.images, 640))
        .map(str::to_owned);
    if picture.is_none()
        && app
            .artist_pages
            .get(&id)
            .is_none_or(|page| matches!(page.artist, Loadable::NotLoaded))
    {
        app.actions.push(Action::RequestArtist(id.clone()));
    }
    let listeners = app.play_counts.get(&uri).copied();
    if listeners.is_none() {
        app.actions.push(Action::RequestPlayCounts(uri.clone()));
    }
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, (width * 0.75).min(300.0) + 64.0),
        Sense::click(),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, 8, Color32::from_white_alpha(18));
    let art = Rect::from_min_size(rect.min, vec2(width, rect.height() - 64.0));
    widgets::paint_cover(
        ui,
        palette,
        picture.as_deref(),
        art,
        8.0,
        Icon::User,
        Some(app.backend.art()),
    );
    // The heading sits over the picture, as Spotify's does.
    gradient(
        painter,
        Rect::from_min_size(art.min, vec2(art.width(), 64.0)),
        Color32::from_black_alpha(140),
        0.0,
    );
    painter.text(
        art.min + vec2(14.0, 14.0),
        egui::Align2::LEFT_TOP,
        gettext(locale, "About the artist"),
        theme::bold(15.0),
        Color32::WHITE,
    );
    let mut words = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_max(
                pos2(rect.left() + 14.0, art.bottom() + 10.0),
                rect.max - vec2(14.0, 8.0),
            ))
            .layout(Layout::top_down(Align::Min)),
    );
    words.spacing_mut().item_spacing.y = 2.0;
    words.add(
        egui::Label::new(
            egui::RichText::new(&artist.name)
                .font(theme::bold(16.0))
                .color(palette.text),
        )
        .truncate()
        .selectable(false),
    );
    if let Some(listeners) = listeners {
        words.add(
            egui::Label::new(
                egui::RichText::new(
                    crate::i18n::ngettext(
                        locale,
                        // Translators: {count} is the number of people who listened
                        // to an artist in the last 28 days, as Spotify counts them.
                        "{count} monthly listener",
                        "{count} monthly listeners",
                        u32::try_from(listeners).unwrap_or(u32::MAX),
                    )
                    .replace("{count}", &crate::util::format_count(listeners)),
                )
                .font(theme::regular(12.5))
                .color(palette.secondary),
            )
            .truncate()
            .selectable(false),
        );
    }
    if response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(gettext(locale, "Go to artist"))
        .clicked()
    {
        app.actions
            .push(Action::Open(crate::model::Page::Artist(id)));
    }
}

/// The now-playing cover, `art_h` of it shown while a Canvas stage takes its
/// place, with the title, artist and save button under it.
fn now_playing_cover(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    art_w: f32,
    art_h: f32,
) {
    let width = ui.available_width();
    let left = ui.cursor().left() + (width - art_w) / 2.0;
    let art = Rect::from_min_size(pos2(left, ui.cursor().top()), vec2(art_w, art_h));
    ui.advance_cursor_after_rect(art);
    widgets::playing_cover(
        ui,
        palette,
        app.backend.art(),
        "now-playing-panel",
        app.small_art(now, art_w),
        art,
        8.0,
    );
    let cover = ui
        .interact(art, ui.id().with("now-playing-cover"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if cover.double_clicked() {
        app.actions.push(Action::TogglePlay);
    }
    cover.on_hover_text(gettext(locale, "Double-click to play or pause"));
    ui.add_space(12.0);
    song_row(app, ui, now, palette, locale);
}

/// The song's title and artists with the save button beside them.
fn song_row(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
) {
    let saved = !now.is_episode && app.is_saved(&now.uri).unwrap_or(false);
    let mut toggle_save = false;
    egui::Sides::new().shrink_left().spacing(8.0).show(
        ui,
        |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.title)
                            .font(theme::bold(20.0))
                            .color(palette.text),
                    )
                    .truncate(),
                );
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&now.subtitle)
                            .font(theme::regular(14.0))
                            .color(palette.secondary),
                    )
                    .truncate(),
                );
            });
        },
        |ui| {
            if now.is_episode {
                return;
            }
            let tooltip = if saved {
                gettext(locale, "Remove from Liked Songs")
            } else {
                gettext(locale, "Save to Liked Songs")
            };
            if saved {
                let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                ui.painter()
                    .circle_filled(rect.center(), 12.0, palette.accent);
                theme::paint_icon(
                    ui,
                    Icon::Check,
                    Rect::from_center_size(rect.center(), vec2(14.0, 14.0)),
                    14.0,
                    palette.on_accent,
                );
                toggle_save = response.on_hover_text(tooltip.as_ref()).clicked();
            } else {
                toggle_save = theme::icon_button(
                    ui,
                    Icon::Heart,
                    20.0,
                    palette.secondary,
                    palette.text,
                    &tooltip,
                )
                .clicked();
            }
        },
    );
    if toggle_save {
        app.actions.push(Action::ToggleSaved(now.uri.clone()));
    }
}

/// The Lyrics view: the top bar, the Kawarp background and the words in the
/// middle of the window, the panels left beside it.
pub fn lyrics_page(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(app.palette.window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            // Spotify's layout: the top bar on the window's own colour, in
            // its theme, the words in a rounded card under it.
            topbar::show(app, ui);
            theme::apply_local(ui, &theme::Palette::dark());
            let card = Rect::from_min_max(
                pos2(rect.left() + PANEL_GAP, ui.cursor().top()),
                pos2(rect.right(), rect.bottom() - PANEL_GAP),
            );
            if card.height() < 80.0 {
                return;
            }
            background(
                app,
                &mut ui.new_child(UiBuilder::new().max_rect(card)),
                card,
            );
            let body = card;
            let side = (body.width() * 0.07).clamp(20.0, 80.0);
            let look = stage::Look {
                font: lyric_size(app, body.width()),
                pad_left: side,
                pad_right: side,
                anchor: stage::Anchor::Center {
                    lift: 24.0 * lyric_size(app, body.width()) / 56.0,
                    rest_top: 0.3,
                },
                mask: (16.0, 64.0),
                minimal: false,
                wheel: true,
            };
            // The card's own lyrics and Up Next switch: the queue takes the
            // words' place in the card, not the window.
            let queue = ui.ctx().data(|data| {
                data.get_temp::<bool>(egui::Id::new("lyrics-card-queue"))
                    .unwrap_or(false)
            });
            if queue {
                up_next_page(app, ui, body);
            } else {
                lyrics_view(app, ui, body, "split", look);
            }
            if let Some(show) = card_switch(app, ui, body, queue) {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(egui::Id::new("lyrics-card-queue"), show));
                if show && matches!(app.queue, Loadable::NotLoaded) {
                    app.actions.push(Action::RefreshQueue);
                }
            }
            view_controls(app, ui, body, false);
            round_corners(&ui.painter().with_clip_rect(rect), card, app.palette.window);
        });
}

/// Spicy Lyrics' full screen page: the song on one half, the cover with
/// the player under it or a Canvas edge to edge, and the words or Up Next
/// on the other; or the compact layout.
fn fullscreen_page(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let top = theme::titlebar_inset(ui.ctx());
    let page = Rect::from_min_max(pos2(rect.left(), rect.top() + top), rect.max);
    let (w, h) = (page.width(), page.height());
    let words = matches!(&app.lyrics, Loadable::Loaded(Some(lyrics)) if !lyrics.instrumental && !lyrics.lines.is_empty());
    let queue = app.show_queue_panel;
    // Below 1000 points the two halves are too narrow; compact is the only
    // layout that fits.
    let compact = app.fullscreen_compact || w < 1000.0;
    if app.fullscreen_nowbar_hidden && !compact {
        words_only_page(app, ui, page, words, queue);
        view_switch(app, ui, page, false);
        view_controls(app, ui, page, true);
        return;
    }
    // Spicy's lyrics and queue switch, at the far corner from the song.
    view_switch(app, ui, page, app.fullscreen_swapped && !compact);
    if compact {
        compact_page(app, ui, page, words, queue);
        view_controls(app, ui, page, true);
        return;
    }
    // The song's half and the words' half; Swap NowBar Side flips them.
    let half = w * 0.5;
    let (song_half, words_half) = if app.fullscreen_swapped {
        (
            Rect::from_min_max(pos2(page.left() + half, page.top()), page.max),
            Rect::from_min_max(page.min, pos2(page.left() + half, page.bottom())),
        )
    } else {
        (
            Rect::from_min_max(page.min, pos2(page.left() + half, page.bottom())),
            Rect::from_min_max(pos2(page.left() + half, page.top()), page.max),
        )
    };
    // A Canvas takes the song's half edge to edge, Spicy's Canvas Stage,
    // fading into the backdrop towards the words with the player at its
    // foot. The change is eased, so a track that gains a Canvas does not
    // jump.
    let stage = ui.ctx().animate_value_with_time(
        egui::Id::new("lyrics-canvas-stage"),
        if canvas_cover::ready(app, ui.ctx()) {
            1.0
        } else {
            0.0
        },
        0.35,
    );
    let stage_rect = Rect::from_min_max(
        pos2(song_half.left(), rect.top()),
        pos2(song_half.right(), rect.bottom()),
    );
    let swapped = app.fullscreen_swapped;
    let shapes = canvas_cover::stage_shapes(app, ui, stage_rect, stage, |x, _| {
        let towards_words = if swapped { 1.0 - x } else { x };
        1.0 - canvas_cover::smoothstep(0.55, 1.0, towards_words)
    });
    let inset = (w * 0.03).clamp(24.0, 56.0);
    if !shapes.is_empty() {
        let painter = ui.painter().with_clip_rect(rect);
        painter.extend(shapes);
        // A dark foot under the player, so it reads over a bright loop.
        let foot = Rect::from_min_max(
            pos2(
                stage_rect.left(),
                stage_rect.bottom() - stage_rect.height() * 0.4,
            ),
            stage_rect.max,
        );
        let mut scrim = egui::Mesh::default();
        let dark = Color32::from_black_alpha((160.0 * stage) as u8);
        scrim.colored_vertex(foot.left_top(), Color32::TRANSPARENT);
        scrim.colored_vertex(foot.right_top(), Color32::TRANSPARENT);
        scrim.colored_vertex(foot.left_bottom(), dark);
        scrim.colored_vertex(foot.right_bottom(), dark);
        scrim.add_triangle(0, 1, 2);
        scrim.add_triangle(1, 3, 2);
        painter.add(egui::Shape::mesh(scrim));
        let dock_w = (song_half.width() - inset * 2.0).min(560.0);
        let dock_left = if swapped {
            song_half.right() - inset - dock_w
        } else {
            song_half.left() + inset
        };
        let dock_rect = Rect::from_min_size(
            pos2(dock_left, page.bottom() - inset - DOCK_HEIGHT),
            vec2(dock_w, DOCK_HEIGHT),
        );
        let mut dock_ui = ui.new_child(UiBuilder::new().max_rect(dock_rect));
        dock_ui.multiply_opacity(stage);
        dock(app, &mut dock_ui, dock_rect, swapped);
    }
    if stage < 1.0 {
        // The cover, out towards the screen's edge, with the player under
        // it: Spicy's Player Below the Cover.
        let bar = (song_half.width() * 0.62)
            .min(h - DOCK_HEIGHT - 80.0)
            .max(160.0);
        let block = bar + 28.0 + DOCK_HEIGHT;
        let art_left = if swapped {
            song_half.right() - inset * 2.0 - bar
        } else {
            song_half.left() + inset * 2.0
        };
        let art = Rect::from_min_size(
            pos2(art_left, page.top() + ((h - block) / 2.0).max(56.0)),
            vec2(bar, bar),
        );
        let mut still = ui.new_child(UiBuilder::new().max_rect(page));
        still.multiply_opacity(1.0 - stage);
        cover(app, &mut still, art, 0.025, false);
        cover_controls(app, &mut still, art);
        let dock_rect = Rect::from_min_size(
            pos2(art.left(), art.bottom() + 28.0),
            vec2(bar, DOCK_HEIGHT),
        );
        let mut dock_ui = still.new_child(UiBuilder::new().max_rect(dock_rect));
        dock(app, &mut dock_ui, dock_rect, false);
    }
    // The words' half: the lyrics, or the queue in their place.
    if queue {
        up_next_page(app, ui, words_half);
    } else if words {
        let font = lyric_size(app, half);
        let (pad_left, pad_right) = if swapped {
            (inset * 1.5, 24.0)
        } else {
            (24.0, inset * 1.5)
        };
        let look = stage::Look {
            font,
            pad_left,
            pad_right,
            anchor: stage::Anchor::Center {
                lift: 30.0 * font / 56.0,
                rest_top: 0.25,
            },
            mask: (16.0, 64.0),
            minimal: true,
            wheel: true,
        };
        lyrics_view(app, ui, words_half, "fullscreen", look);
    } else {
        let note_rect = Rect::from_center_size(words_half.center(), vec2(360.0, 160.0));
        let mut note = ui.new_child(
            UiBuilder::new()
                .max_rect(note_rect)
                .layout(Layout::top_down(Align::Center)),
        );
        match shown_lyrics(app) {
            Ok(_) | Err(Missing::Nothing) => {}
            Err(why) => missing(app, &mut note, why),
        }
    }
    // After the lyrics, so their click area cannot take the buttons.
    view_controls(app, ui, page, true);
}

/// Full screen with the song side hidden: the words, or Up Next, across
/// the whole screen.
fn words_only_page(app: &mut App, ui: &mut egui::Ui, page: Rect, words: bool, queue: bool) {
    let w = page.width();
    let inset = (w * 0.1).clamp(40.0, 220.0);
    let body = Rect::from_min_max(
        pos2(page.left() + inset, page.top()),
        pos2(page.right() - inset, page.bottom()),
    );
    if queue {
        up_next_page(app, ui, body);
    } else if words {
        let font = lyric_size(app, w * 0.7);
        let look = stage::Look {
            font,
            pad_left: 0.0,
            pad_right: 0.0,
            anchor: stage::Anchor::Center {
                lift: 30.0 * font / 56.0,
                rest_top: 0.25,
            },
            mask: (16.0, 64.0),
            minimal: true,
            wheel: true,
        };
        lyrics_view(app, ui, body, "fullscreen", look);
    } else {
        let mut note = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_center_size(page.center(), vec2(360.0, 160.0)))
                .layout(Layout::top_down(Align::Center)),
        );
        match shown_lyrics(app) {
            Ok(_) | Err(Missing::Nothing) => {}
            Err(why) => missing(app, &mut note, why),
        }
    }
}

/// Full screen's compact layout, Spicy's Compact Mode: a cover with the
/// song beside it at the top, the words under them, and the player along
/// the foot.
fn compact_page(app: &mut App, ui: &mut egui::Ui, page: Rect, words: bool, queue: bool) {
    let (w, h) = (page.width(), page.height());
    let inset = (w * 0.06).clamp(24.0, 120.0);
    let bar = (h * 0.16).clamp(72.0, 180.0);
    let art = Rect::from_min_size(pos2(page.left() + inset, page.top() + 84.0), vec2(bar, bar));
    cover(app, ui, art, 0.04, true);
    let text = Rect::from_min_max(
        pos2(art.right() + bar * 0.18, art.top()),
        pos2(page.right() - inset, art.bottom()),
    );
    let size = (bar * 0.3).clamp(24.0, 48.0);
    song_text(app, ui, text, size, size * 0.6, Align::Min, true);
    // Clear of the lyrics and Up Next switch in the corner.
    let dock_w = (w - inset * 2.0 - 140.0).clamp(280.0, 620.0);
    let dock_rect = Rect::from_min_max(
        pos2(page.left() + inset, page.bottom() - 24.0 - DOCK_CONTROLS),
        pos2(page.left() + inset + dock_w, page.bottom() - 24.0),
    );
    let mut dock_ui = ui.new_child(UiBuilder::new().max_rect(dock_rect));
    dock_controls(app, &mut dock_ui, dock_rect);
    let body = Rect::from_min_max(
        pos2(page.left(), art.bottom() + 12.0),
        pos2(page.right(), dock_rect.top() - 12.0),
    );
    if queue {
        up_next_page(app, ui, body);
    } else if words {
        let font = lyric_size(app, w);
        let look = stage::Look {
            font,
            pad_left: inset,
            pad_right: inset,
            anchor: stage::Anchor::Top(font * 1.4),
            mask: (16.0, 64.0),
            minimal: true,
            wheel: true,
        };
        lyrics_view(app, ui, body, "fullscreen", look);
    } else {
        let mut note = ui.new_child(
            UiBuilder::new()
                .max_rect(body.shrink(inset))
                .layout(Layout::top_down(Align::Min)),
        );
        match shown_lyrics(app) {
            Ok(_) | Err(Missing::Nothing) => {}
            Err(why) => missing(app, &mut note, why),
        }
    }
}

/// The view buttons in Spicy's frosted pill. In full screen, at the top on
/// the words' side: compact mode, swap sides, the system's own full screen,
/// settings and leave; in the Lyrics view, at the top right: settings, full
/// screen and close.
fn view_controls(app: &mut App, ui: &mut egui::Ui, page: Rect, fullscreen: bool) {
    let locale = app.locale;
    let compact = app.fullscreen_compact || page.width() < 1000.0;
    let mut buttons: Vec<(Icon, String, Action, bool)> = Vec::new();
    if fullscreen {
        // Spicy's order: compact mode, the NowBar, swap sides, full screen.
        buttons.push((
            Icon::LayoutPanelTop,
            if compact {
                gettext(locale, "Disable compact mode").to_string()
            } else {
                gettext(locale, "Compact mode").to_string()
            },
            Action::ToggleFullscreenCompact,
            app.fullscreen_compact,
        ));
        if !compact {
            buttons.push((
                Icon::PanelLeft,
                gettext(locale, "NowBar").to_string(),
                Action::ToggleFullscreenNowBar,
                !app.fullscreen_nowbar_hidden,
            ));
        }
        if !compact && !app.fullscreen_nowbar_hidden {
            buttons.push((
                Icon::ArrowLeftRight,
                gettext(locale, "Swap NowBar side").to_string(),
                Action::SwapFullscreenSides,
                false,
            ));
        }
        let native = ui.input(|input| input.viewport().fullscreen.unwrap_or(false));
        buttons.push((
            Icon::MaximizeScreen,
            if native {
                gettext(locale, "Leave system full screen").to_string()
            } else {
                gettext(locale, "System full screen").to_string()
            },
            Action::ToggleNativeFullscreen,
            native,
        ));
    }
    let count = buttons.len() as f32 + if fullscreen { 2.0 } else { 3.0 };
    let size = vec2(count * 38.0 + (count + 1.0) * 6.0, 50.0);
    // Centred at the top of full screen, as Spicy's; at the top right of the
    // Lyrics view.
    let pill = if fullscreen {
        Rect::from_min_size(
            pos2(page.center().x - size.x / 2.0, page.top() + 16.0),
            size,
        )
    } else {
        Rect::from_min_size(pos2(page.right() - 20.0 - size.x, page.top() + 12.0), size)
    };
    ui.painter().rect(
        pill,
        25,
        Color32::from_black_alpha(90),
        egui::Stroke::new(1.0, Color32::from_white_alpha(30)),
        egui::StrokeKind::Inside,
    );
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(pill.shrink2(vec2(6.0, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 6.0;
    for (icon, tip, action, on) in buttons {
        if pill_control(&mut row, icon, &tip, on).clicked() {
            app.actions.push(action);
        }
    }
    let settings = pill_control(
        &mut row,
        Icon::Settings,
        &gettext(locale, "Lyrics settings"),
        false,
    );
    lyrics_settings_popup(app, &settings);
    if fullscreen {
        if pill_control(
            &mut row,
            Icon::X,
            &gettext(locale, "Leave full screen (Esc)"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::SetLyricsFullscreen(false));
        }
    } else {
        if pill_control(
            &mut row,
            Icon::Expand,
            &gettext(locale, "Full screen lyrics"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::SetLyricsFullscreen(true));
        }
        if pill_control(&mut row, Icon::X, &gettext(locale, "Close"), false).clicked() {
            app.actions.push(Action::ToggleLyricsPanel);
        }
    }
}

/// Spicy's switch between the lyrics and Up Next, a frosted pill at the
/// bottom corner of the words' side with the shown one lit.
fn view_switch(app: &mut App, ui: &mut egui::Ui, page: Rect, left: bool) {
    let locale = app.locale;
    let size = vec2(2.0 * 42.0 + 3.0 * 4.0, 50.0);
    let pill = if left {
        Rect::from_min_size(
            pos2(page.left() + 24.0, page.bottom() - 24.0 - size.y),
            size,
        )
    } else {
        Rect::from_min_size(page.max - size - vec2(24.0, 24.0), size)
    };
    ui.painter().rect(
        pill,
        25,
        Color32::from_black_alpha(90),
        egui::Stroke::new(1.0, Color32::from_white_alpha(30)),
        egui::StrokeKind::Inside,
    );
    let queue = app.show_queue_panel;
    for (index, (icon, tip, lit)) in [
        (Icon::Mic, gettext(locale, "Lyrics"), !queue),
        (Icon::ListVideo, gettext(locale, "Up next"), queue),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::from_min_size(
            pill.min + vec2(4.0 + index as f32 * 46.0, 4.0),
            vec2(42.0, 42.0),
        );
        let response = ui
            .interact(rect, ui.id().with(("view-switch", index)), Sense::click())
            .on_hover_text(tip.as_ref())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, lit, tip.as_ref())
        });
        let shown = ui.ctx().animate_bool_with_time(response.id, lit, 0.18);
        if shown > 0.0 {
            ui.painter().circle_filled(
                rect.center(),
                21.0,
                Color32::from_white_alpha((230.0 * shown) as u8),
            );
        }
        let color = Color32::WHITE.lerp_to_gamma(Color32::BLACK, shown);
        theme::paint_icon(ui, icon, rect, 19.0, color);
        if response.clicked() && !lit {
            app.actions.push(Action::ToggleQueuePanel);
        }
    }
}

/// The Lyrics view's switch between the words and Up Next; returns the
/// view chosen this frame, if any.
fn card_switch(app: &App, ui: &mut egui::Ui, card: Rect, queue: bool) -> Option<bool> {
    let locale = app.locale;
    let size = vec2(2.0 * 42.0 + 3.0 * 4.0, 50.0);
    let pill = Rect::from_min_size(card.max - size - vec2(20.0, 20.0), size);
    ui.painter().rect(
        pill,
        25,
        Color32::from_black_alpha(90),
        egui::Stroke::new(1.0, Color32::from_white_alpha(30)),
        egui::StrokeKind::Inside,
    );
    let mut chosen = None;
    for (index, (icon, tip, lit)) in [
        (Icon::Mic, gettext(locale, "Lyrics"), !queue),
        (Icon::ListVideo, gettext(locale, "Up next"), queue),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::from_min_size(
            pill.min + vec2(4.0 + index as f32 * 46.0, 4.0),
            vec2(42.0, 42.0),
        );
        let response = ui
            .interact(rect, ui.id().with(("card-switch", index)), Sense::click())
            .on_hover_text(tip.as_ref())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, lit, tip.as_ref())
        });
        let shown = ui.ctx().animate_bool_with_time(response.id, lit, 0.18);
        if shown > 0.0 {
            ui.painter().circle_filled(
                rect.center(),
                21.0,
                Color32::from_white_alpha((230.0 * shown) as u8),
            );
        }
        let color = Color32::WHITE.lerp_to_gamma(Color32::BLACK, shown);
        theme::paint_icon(ui, icon, rect, 19.0, color);
        if response.clicked() && !lit {
            chosen = Some(index == 1);
        }
    }
    chosen
}

/// Spicy's Up Next page in full screen: big rows of what plays next.
fn up_next_page(app: &mut App, ui: &mut egui::Ui, page: Rect) {
    let palette = theme::Palette::dark();
    let locale = app.locale;
    let inset = (page.width() * 0.07).clamp(24.0, 120.0);
    let column = Rect::from_min_max(
        pos2(page.left() + inset, page.top() + 84.0),
        pos2(page.right() - inset, page.bottom() - 90.0),
    );
    let title = (page.width() * 0.05).clamp(28.0, 44.0);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(column));
    theme::text(
        &mut ui,
        gettext(locale, "Up next"),
        theme::bold(title),
        Color32::WHITE,
    );
    if let Some(left) = queue_time_left(app) {
        ui.add_space(2.0);
        theme::text(
            &mut ui,
            gettext(locale, "{time} left in the queue")
                .replace("{time}", &crate::util::format_total_ms(locale, left)),
            theme::medium(15.0),
            Color32::from_white_alpha(170),
        );
    }
    ui.add_space(18.0);
    let Some(now) = app.now_playing() else {
        return;
    };
    let rows: Vec<(usize, crate::api::models::PlayableItem)> = app
        .queue
        .get()
        .map(|queue| {
            queue
                .queue
                .iter()
                .enumerate()
                .filter(|(_, item)| item.uri() != now.uri.as_str())
                .map(|(index, item)| (index, item.clone()))
                .collect()
        })
        .unwrap_or_default();
    if rows.is_empty() {
        if matches!(app.queue, Loadable::NotLoaded) {
            app.actions.push(Action::RefreshQueue);
        }
        theme::text(
            &mut ui,
            gettext(locale, "Nothing queued"),
            theme::medium(17.0),
            Color32::from_white_alpha(170),
        );
        return;
    }
    ui.spacing_mut().scroll.fade.strength = 0.0;
    egui::ScrollArea::vertical()
        .id_salt("up-next-page")
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
            for (index, item) in rows {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
                let lit = ui
                    .ctx()
                    .animate_bool_with_time(response.id, response.hovered(), 0.12);
                if lit > 0.0 {
                    ui.painter().rect_filled(
                        rect.expand2(vec2(12.0, 2.0)),
                        14,
                        Color32::from_white_alpha((22.0 * lit) as u8),
                    );
                }
                let art = Rect::from_min_size(rect.min + vec2(0.0, 6.0), vec2(60.0, 60.0));
                widgets::paint_cover(
                    ui,
                    &palette,
                    app.item_image(&item, 128).as_deref(),
                    art,
                    8.0,
                    Icon::Music,
                    Some(app.backend.art()),
                );
                let text = Rect::from_min_max(
                    pos2(art.right() + 18.0, rect.top() + 12.0),
                    pos2(rect.right() - 80.0, rect.bottom() - 10.0),
                );
                let mut words = ui.new_child(
                    UiBuilder::new()
                        .max_rect(text)
                        .layout(Layout::top_down(Align::Min)),
                );
                words.spacing_mut().item_spacing.y = 2.0;
                words.add(
                    egui::Label::new(
                        egui::RichText::new(item.name())
                            .font(theme::semibold(19.0))
                            .color(Color32::WHITE),
                    )
                    .truncate()
                    .selectable(false),
                );
                words.add(
                    egui::Label::new(
                        egui::RichText::new(item.subtitle())
                            .font(theme::regular(15.0))
                            .color(Color32::from_white_alpha(170)),
                    )
                    .truncate()
                    .selectable(false),
                );
                ui.painter().text(
                    pos2(rect.right(), rect.center().y),
                    egui::Align2::RIGHT_CENTER,
                    crate::util::format_duration_ms(item.duration_ms()),
                    theme::regular(15.0),
                    Color32::from_white_alpha(170),
                );
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(gettext(locale, "Play"))
                    .clicked()
                {
                    app.actions.push(Action::PlayFromRow {
                        context: crate::model::RowContext::Queue,
                        uri: item.uri().to_string(),
                        index: index as u32,
                    });
                }
                ui.add_space(6.0);
            }
        });
}

/// A borderless round button in the full-screen pill, lit while hovered.
fn pill_control(ui: &mut egui::Ui, icon: Icon, tooltip: &str, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tooltip));
    let lit = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    let alpha = if on { 200.0 } else { 40.0 * lit };
    if alpha > 0.0 {
        ui.painter()
            .circle_filled(rect.center(), 19.0, Color32::from_white_alpha(alpha as u8));
    }
    let color = if on { Color32::BLACK } else { Color32::WHITE };
    theme::paint_icon(ui, icon, rect, 18.0, color);
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The player's controls under the song: the progress bar and its times,
/// then shuffle, previous, play, next and repeat, and the volume.
const DOCK_CONTROLS: f32 = 110.0;
/// The whole dock: the title and artists, then the controls.
const DOCK_HEIGHT: f32 = 76.0 + DOCK_CONTROLS;

/// Full screen's player, Spotify's own: the song with its save button, the
/// progress bar with its times, then the transport and the volume. `right`
/// aligns the title to the right, for the swapped side.
fn dock(app: &mut App, ui: &mut egui::Ui, rect: Rect, right: bool) {
    let Some(now) = app.now_playing() else {
        return;
    };
    let palette = theme::Palette::dark();
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 70.0));
    let save = 40.0;
    let words = if right {
        Rect::from_min_max(pos2(head.left() + save + 8.0, head.top()), head.max)
    } else {
        Rect::from_min_max(head.min, pos2(head.right() - save - 8.0, head.bottom()))
    };
    let mut text = ui.new_child(UiBuilder::new().max_rect(words).layout(Layout::top_down(
        if right { Align::Max } else { Align::Min },
    )));
    text.spacing_mut().item_spacing.y = 2.0;
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.title)
                .font(theme::lyrics_face(800, 34.0))
                .color(Color32::WHITE),
        )
        .truncate(),
    );
    text.add(
        egui::Label::new(
            egui::RichText::new(&now.subtitle)
                .font(theme::regular(19.0))
                .color(Color32::from_white_alpha(185)),
        )
        .truncate(),
    );
    if !now.is_episode {
        let saved = app.is_saved(&now.uri).unwrap_or(false);
        let (icon, tip, color) = if saved {
            (
                Icon::CircleCheck,
                gettext(app.locale, "Add to playlist"),
                palette.accent,
            )
        } else {
            (
                Icon::CirclePlus,
                gettext(app.locale, "Save to Liked Songs"),
                Color32::WHITE,
            )
        };
        let spot = if right {
            Rect::from_min_size(pos2(head.left(), head.top() + 10.0), vec2(save, save))
        } else {
            Rect::from_min_size(
                pos2(head.right() - save, head.top() + 10.0),
                vec2(save, save),
            )
        };
        let mut button = ui.new_child(
            UiBuilder::new()
                .max_rect(spot)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if theme::icon_button(&mut button, icon, 28.0, color, color, &tip).clicked() {
            app.actions.push(Action::ToggleSaved(now.uri.clone()));
        }
    }
    let controls = Rect::from_min_max(pos2(rect.left(), rect.top() + 76.0), rect.max);
    dock_controls(app, ui, controls);
}

/// The controls of the full-screen dock, filling `rect`: Spotify's progress
/// bar with its times under it, then a big play button among its peers and
/// the volume at the end.
fn dock_controls(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    use super::widgets::{SliderEvent, thin_slider};
    let Some(now) = app.now_playing() else {
        return;
    };
    let palette = theme::Palette::dark();
    let locale = app.locale;
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 16.0));
    let mut slider = ui.new_child(UiBuilder::new().max_rect(bar));
    let (position, duration) = (now.position_ms, now.duration_ms);
    let fraction = if duration > 0 {
        position as f32 / duration as f32
    } else {
        0.0
    };
    match thin_slider(
        &mut slider,
        &palette,
        egui::Id::new("dock-seek"),
        &gettext(locale, "Playback position (%)"),
        app.seek_preview.unwrap_or(fraction),
        rect.width(),
        None,
    ) {
        SliderEvent::Dragging(value) => app.seek_preview = Some(value),
        SliderEvent::Committed(value) => {
            app.seek_preview = None;
            if duration > 0 {
                app.actions
                    .push(Action::Seek((value * duration as f32) as u32));
            }
        }
        SliderEvent::None => {}
    }
    let shown = app
        .seek_preview
        .map_or(position, |fraction| (fraction * duration as f32) as u32);
    let times = rect.top() + 30.0;
    let dim = Color32::from_white_alpha(175);
    ui.painter().text(
        pos2(rect.left(), times),
        egui::Align2::LEFT_CENTER,
        crate::util::format_duration_ms(shown),
        theme::regular(14.0),
        dim,
    );
    ui.painter().text(
        pos2(rect.right(), times),
        egui::Align2::RIGHT_CENTER,
        crate::util::format_duration_ms(duration),
        theme::regular(14.0),
        dim,
    );
    // The transport and the volume on one row, centred on the play button.
    let row = Rect::from_min_max(pos2(rect.left(), rect.top() + 46.0), rect.max);
    let volume_w = (rect.width() * 0.28).clamp(90.0, 170.0);
    let transport = Rect::from_min_max(row.min, pos2(row.right() - volume_w - 16.0, row.bottom()));
    let white = Color32::WHITE;
    let soft = Color32::from_white_alpha(215);
    let lit = |on: bool| if on { palette.accent } else { soft };
    // Five slots across the transport: shuffle, previous, play, next, repeat.
    let slot = transport.width() / 5.0;
    let centre = |index: usize| {
        pos2(
            transport.left() + slot * (index as f32 + 0.5),
            row.center().y,
        )
    };
    let button = |ui: &mut egui::Ui, index: usize, size: f32| {
        ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_center_size(centre(index), vec2(size, size)))
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        )
    };
    if theme::icon_button(
        &mut button(ui, 0, 44.0),
        Icon::Shuffle,
        24.0,
        lit(now.shuffle),
        white,
        &gettext(locale, "Shuffle"),
    )
    .clicked()
    {
        app.actions.push(Action::ToggleShuffle);
    }
    if theme::icon_button(
        &mut button(ui, 1, 48.0),
        Icon::SkipBackFilled,
        30.0,
        white,
        white,
        &gettext(locale, "Previous"),
    )
    .clicked()
    {
        app.actions.push(Action::Previous);
    }
    let (icon, tip) = if now.playing {
        (Icon::PauseFilled, gettext(locale, "Pause"))
    } else {
        (Icon::PlayFilled, gettext(locale, "Play"))
    };
    if theme::circle_button(
        &mut button(ui, 2, 60.0),
        icon,
        60.0,
        white,
        white,
        Color32::BLACK,
        &tip,
    )
    .clicked()
    {
        app.actions.push(Action::TogglePlay);
    }
    if theme::icon_button(
        &mut button(ui, 3, 48.0),
        Icon::SkipForwardFilled,
        30.0,
        white,
        white,
        &gettext(locale, "Next"),
    )
    .clicked()
    {
        app.actions.push(Action::Next);
    }
    let (icon, on, tip) = match now.repeat {
        crate::player::RepeatMode::Off => (Icon::Repeat, false, gettext(locale, "Repeat")),
        crate::player::RepeatMode::Context => (Icon::Repeat, true, gettext(locale, "Repeat one")),
        crate::player::RepeatMode::Track => (Icon::Repeat1, true, gettext(locale, "Repeat off")),
    };
    if theme::icon_button(&mut button(ui, 4, 44.0), icon, 24.0, lit(on), white, &tip).clicked() {
        app.actions.push(Action::CycleRepeat);
    }
    let volume = Rect::from_min_max(pos2(row.right() - volume_w, row.top()), row.max);
    let mut volume_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(volume)
            .layout(Layout::left_to_right(Align::Center)),
    );
    volume_ui.add_enabled_ui(now.can_set_volume, |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let shown = app
            .volume_preview
            .unwrap_or(now.volume_percent as f32 / 100.0);
        let icon = if shown <= 0.0 {
            Icon::VolumeX
        } else {
            Icon::Volume2
        };
        if theme::icon_button(ui, icon, 20.0, soft, white, &gettext(locale, "Mute")).clicked() {
            app.actions.push(Action::ToggleMute);
        }
        let width = ui.available_width();
        match thin_slider(
            ui,
            &palette,
            egui::Id::new("dock-volume"),
            &gettext(locale, "Volume (%)"),
            shown,
            width,
            Some(0.05),
        ) {
            SliderEvent::Dragging(value) => {
                app.volume_preview = Some(value);
                app.actions
                    .push(Action::PreviewVolume((value * 100.0).round() as u8));
            }
            SliderEvent::Committed(value) => {
                app.volume_preview = None;
                app.actions
                    .push(Action::SetVolume((value * 100.0).round() as u8));
            }
            SliderEvent::None => {}
        }
    });
}

/// Spicy's controls over the cover: hovering it fades in a veil with a big
/// save heart, the transport along its foot and a tall volume bar at its
/// edge, so the cover itself is the player.
fn cover_controls(app: &mut App, ui: &mut egui::Ui, art: Rect) {
    let Some(now) = app.now_playing() else {
        return;
    };
    let locale = app.locale;
    let hovered = ui.rect_contains_pointer(art.expand(4.0));
    let shown = ui.ctx().animate_bool_with_time(
        egui::Id::new(("cover-controls", art.left() as i32)),
        hovered,
        0.2,
    );
    if shown <= 0.01 {
        return;
    }
    let radius = (art.width() * 0.025).min(127.0) as u8;
    ui.painter().rect_filled(
        art,
        radius,
        Color32::from_black_alpha((110.0 * shown) as u8),
    );
    let mut over = ui.new_child(UiBuilder::new().max_rect(art));
    over.multiply_opacity(shown);
    let white = Color32::WHITE;
    let size = art.width();
    // The save heart in the middle.
    if !now.is_episode {
        let saved = app.is_saved(&now.uri).unwrap_or(false);
        let heart = Rect::from_center_size(
            art.center() - vec2(0.0, size * 0.08),
            vec2(size * 0.32, size * 0.32),
        );
        let mut cell = over.new_child(
            UiBuilder::new()
                .max_rect(heart)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        let (icon, tip) = if saved {
            (
                Icon::HeartFilled,
                gettext(locale, "Remove from Liked Songs"),
            )
        } else {
            (Icon::Heart, gettext(locale, "Save to Liked Songs"))
        };
        if theme::icon_button(&mut cell, icon, size * 0.24, white, white, &tip).clicked() {
            app.actions.push(Action::ToggleSaved(now.uri.clone()));
        }
    }
    // The transport across the foot.
    let row_y = art.bottom() - size * 0.14;
    let slot = size * 0.7 / 5.0;
    let left = art.center().x - size * 0.35;
    let (play_icon, play_tip) = if now.playing {
        (Icon::PauseFilled, gettext(locale, "Pause"))
    } else {
        (Icon::PlayFilled, gettext(locale, "Play"))
    };
    let lit = |on: bool| {
        if on {
            theme::Palette::dark().accent
        } else {
            white
        }
    };
    let (repeat_icon, repeat_on, repeat_tip) = match now.repeat {
        crate::player::RepeatMode::Off => (Icon::Repeat, false, gettext(locale, "Repeat")),
        crate::player::RepeatMode::Context => (Icon::Repeat, true, gettext(locale, "Repeat one")),
        crate::player::RepeatMode::Track => (Icon::Repeat1, true, gettext(locale, "Repeat off")),
    };
    let buttons = [
        (
            Icon::Shuffle,
            0.06,
            lit(now.shuffle),
            gettext(locale, "Shuffle"),
            Action::ToggleShuffle,
        ),
        (
            Icon::SkipBackFilled,
            0.085,
            white,
            gettext(locale, "Previous"),
            Action::Previous,
        ),
        (play_icon, 0.11, white, play_tip, Action::TogglePlay),
        (
            Icon::SkipForwardFilled,
            0.085,
            white,
            gettext(locale, "Next"),
            Action::Next,
        ),
        (
            repeat_icon,
            0.06,
            lit(repeat_on),
            repeat_tip,
            Action::CycleRepeat,
        ),
    ];
    for (index, (icon, scale, colour, tip, action)) in buttons.into_iter().enumerate() {
        let centre = pos2(left + slot * (index as f32 + 0.5), row_y);
        let glyph = size * scale;
        let mut cell = over.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_center_size(
                    centre,
                    vec2(glyph + 16.0, glyph + 16.0),
                ))
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if theme::icon_button(&mut cell, icon, glyph, colour, white, &tip).clicked() {
            app.actions.push(action);
        }
    }
    // A tall volume bar at the right edge, filling from the foot.
    if now.can_set_volume {
        let track = Rect::from_min_size(
            pos2(art.right() - size * 0.08, art.top() + size * 0.3),
            vec2(size * 0.035, size * 0.34),
        );
        let response = over.interact(
            track.expand(8.0),
            egui::Id::new("cover-volume"),
            Sense::click_and_drag(),
        );
        let volume = app
            .volume_preview
            .unwrap_or(now.volume_percent as f32 / 100.0);
        let at = |pos: egui::Pos2| ((track.bottom() - pos.y) / track.height()).clamp(0.0, 1.0);
        if (response.dragged() || response.clicked())
            && let Some(pos) = response.interact_pointer_pos()
        {
            let value = at(pos);
            app.volume_preview = Some(value);
            app.actions
                .push(Action::PreviewVolume((value * 100.0).round() as u8));
        }
        if (response.drag_stopped() || response.clicked())
            && let Some(value) = app.volume_preview.take()
        {
            app.actions
                .push(Action::SetVolume((value * 100.0).round() as u8));
        }
        let rounding = (track.width() / 2.0) as u8;
        over.painter()
            .rect_filled(track, rounding, Color32::from_white_alpha(40));
        let filled = Rect::from_min_max(
            pos2(track.left(), track.bottom() - track.height() * volume),
            track.max,
        );
        over.painter().rect_filled(filled, rounding, white);
    }
}

/// The cover, rounded by `corner` of its side, with Spicy's soft shadow;
/// `canvas` plays the song's Canvas in it, cropped square.
fn cover(app: &mut App, ui: &mut egui::Ui, rect: Rect, corner: f32, canvas: bool) {
    let Some(now) = app.now_playing() else { return };
    let radius = rect.width() * corner;
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 9],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(69),
        }
        .as_shape(rect, radius),
    );
    widgets::playing_cover(
        ui,
        &theme::Palette::dark(),
        app.backend.art(),
        "fullscreen-lyrics",
        now.art_url.as_deref().or(now.art_small.as_deref()),
        rect,
        radius,
    );
    if canvas {
        canvas_cover::paint(app, ui, rect, radius);
    }
    let art = now.art_url.is_some() || now.art_small.is_some();
    cover_opens_immersive(app, ui, rect, art);
}

/// The song's name (weight 900 on desktop; the heaviest here) at 0.95 and
/// the artists at 0.7.
fn song_text(
    app: &App,
    ui: &mut egui::Ui,
    rect: Rect,
    title: f32,
    artists: f32,
    align: Align,
    centred: bool,
) {
    let Some(now) = app.now_playing() else { return };
    let layout = if centred {
        Layout::top_down(align)
            .with_main_align(Align::Center)
            .with_main_justify(true)
    } else {
        Layout::top_down(align)
    };
    let mut text = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    text.spacing_mut().item_spacing.y = 2.0;
    let inner = |ui: &mut egui::Ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(&now.title)
                    .font(theme::lyrics_face(700, title))
                    .color(Color32::from_white_alpha(242)),
            )
            .truncate(),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(&now.subtitle)
                    .font(theme::regular(artists))
                    .color(Color32::from_white_alpha(179)),
            )
            .truncate(),
        );
    };
    if centred {
        text.vertical(inner);
    } else {
        inner(&mut text);
    }
}

fn background(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    #[cfg(feature = "milkdrop")]
    if milkdrop_backdrop(app, ui, rect) {
        return;
    }
    styled_background(app, ui, rect, (2.5, 0.65));
}

/// The lyrics views' background in the chosen style: Kawarp, a still image,
/// the cover's colours, or the window's own colour. `filter` is Kawarp's
/// saturation and brightness.
fn styled_background(app: &mut App, ui: &mut egui::Ui, rect: Rect, filter: (f32, f32)) {
    use crate::settings::LyricsBackground;
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    match app.settings.lyrics_background {
        LyricsBackground::Dynamic => {
            backdrop::paint(app, ui, rect, filter);
        }
        LyricsBackground::None => {
            painter.rect_filled(rect, 0, app.palette.window);
        }
        LyricsBackground::Colors => {
            painter.rect_filled(rect, 0, Color32::BLACK);
            let colours = app.now_playing_art_colours().unwrap_or(&[]);
            let pick = |index: usize, fallback: [u8; 3]| {
                let [r, g, b] = colours.get(index).copied().unwrap_or(fallback);
                Color32::from_rgb(r, g, b)
            };
            // Spicy's Cover Colors: the deep colour under, the bright one
            // fading down from the top, darkened at the foot.
            let low = pick(1, [40, 40, 60]).gamma_multiply(0.55);
            let high = pick(0, [90, 90, 120]).gamma_multiply(0.85);
            let low = eased_colour(ui.ctx(), "bg-colours-low", low);
            let high = eased_colour(ui.ctx(), "bg-colours-high", high);
            painter.rect_filled(rect, 0, low);
            let band = Rect::from_min_max(
                rect.min,
                pos2(rect.right(), rect.top() + rect.height() * 0.9),
            );
            gradient(&painter, band, high, 0.0);
            let foot = Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max);
            let mut shade = egui::Mesh::default();
            shade.colored_vertex(foot.left_top(), Color32::TRANSPARENT);
            shade.colored_vertex(foot.right_top(), Color32::TRANSPARENT);
            shade.colored_vertex(foot.left_bottom(), Color32::from_black_alpha(80));
            shade.colored_vertex(foot.right_bottom(), Color32::from_black_alpha(80));
            shade.add_triangle(0, 1, 2);
            shade.add_triangle(1, 3, 2);
            painter.add(egui::Shape::mesh(shade));
        }
        LyricsBackground::Artist | LyricsBackground::Cover => {
            painter.rect_filled(rect, 0, Color32::BLACK);
            let url = background_image(app);
            if let Some(url) = url {
                let blur = app.settings.lyrics_background_blur as f32;
                // Spicy's still background: the image cropped to cover the
                // page, scaled up a touch, dimmed so the words read.
                let shown = rect.expand(rect.width().max(rect.height()) * 0.06 + blur);
                let mut image_ui = ui.new_child(UiBuilder::new().max_rect(shown));
                image_ui.set_clip_rect(rect.intersect(ui.clip_rect()));
                widgets::paint_cover(
                    &image_ui,
                    &app.palette,
                    Some(url.as_str()),
                    shown,
                    0.0,
                    Icon::Music,
                    Some(app.backend.art()),
                );
                if blur > 0.0 {
                    // A soft veil stands in for the blur on a still image.
                    painter.rect_filled(
                        rect,
                        0,
                        Color32::from_black_alpha((blur * 4.0).min(110.0) as u8),
                    );
                }
            }
            painter.rect_filled(rect, 0, Color32::from_black_alpha(115));
        }
    }
}

/// `target`, reached over about a second and a half from the colour shown
/// last time, as Spicy's Cover Colors fade between songs.
fn eased_colour(ctx: &egui::Context, key: &str, target: Color32) -> Color32 {
    let [r, g, b, a] = target.to_array();
    let channel = |name: &str, value: u8| {
        ctx.animate_value_with_time(egui::Id::new((key, name)), f32::from(value), 1.5)
            .round() as u8
    };
    Color32::from_rgba_premultiplied(
        channel("r", r),
        channel("g", g),
        channel("b", b),
        channel("a", a),
    )
}

/// The still background's picture: the artist's photo for Artist image,
/// else the cover.
fn background_image(app: &mut App) -> Option<String> {
    let now = app.now_playing()?;
    let cover = now.art_url.clone().or(now.art_small.clone());
    if app.settings.lyrics_background != crate::settings::LyricsBackground::Artist {
        return cover;
    }
    let id = now.artists.first().and_then(|artist| artist.id.clone())?;
    let photo = app
        .known_artist(&id)
        .or_else(|| app.artist_pages.get(&id).and_then(|page| page.artist.get()))
        .and_then(|artist| crate::api::models::pick_image(&artist.images, 1280))
        .map(str::to_owned);
    if photo.is_none()
        && app
            .artist_pages
            .get(&id)
            .is_none_or(|page| matches!(page.artist, Loadable::NotLoaded))
    {
        app.actions.push(Action::RequestArtist(id));
    }
    photo.or(cover)
}

/// The credits required beside the words, at the end of the scroll.
#[allow(clippy::too_many_arguments)]
fn attribution(
    ui: &mut egui::Ui,
    lyrics: &Lyrics,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    position_ms: u32,
    refined: bool,
    follow_last_line: bool,
) {
    let Some(attribution) = &lyrics.attribution else {
        return;
    };
    // A song that ends on a duet line sung from the right has its credits
    // there too, stepped in by the same amount as the line.
    let indent = if follow_last_line
        && lyrics
            .lines
            .last()
            .is_some_and(|line| line.opposite_aligned && !crate::bidi::is_rtl(&line.text))
    {
        (ui.available_width() * 0.07).min(56.0)
    } else {
        0.0
    };
    if refined {
        // Quiet type close under the last line, dim until the song has been
        // sung through.
        let last_end = lyrics
            .lines
            .iter()
            .filter_map(|line| line.end_ms.or(line.at_ms))
            .max()
            .unwrap_or(0);
        let fade = if position_ms >= last_end { 1.0 } else { 0.5 };
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.vertical(|ui| {
                attribution_text(ui, attribution, lyrics, palette, locale, fade, false);
            });
        });
        ui.add_space(14.0);
        return;
    }
    ui.add_space(24.0);
    let (fill, stroke) = if palette.dark {
        (Color32::from_white_alpha(8), Color32::from_white_alpha(18))
    } else {
        (Color32::from_black_alpha(6), Color32::from_black_alpha(14))
    };
    Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, stroke))
        .corner_radius(12)
        .inner_margin(Margin {
            left: 14 + indent as i8,
            right: 14,
            top: 12,
            bottom: 12,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            attribution_text(ui, attribution, lyrics, palette, locale, 1.0, true);
        });
    ui.add_space(14.0);
}

/// The provider, the people and the writers, shared by the card and the
/// refined row. `fade` dims the whole block while the song is still playing.
fn attribution_text(
    ui: &mut egui::Ui,
    attribution: &crate::lyrics::Attribution,
    lyrics: &Lyrics,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    fade: f32,
    card: bool,
) {
    theme::text(
        ui,
        crate::lyrics::attribution_title(attribution, locale),
        theme::semibold(if card { 12.0 } else { 11.0 }),
        palette.text.gamma_multiply(0.9 * fade),
    );
    if attribution.source.is_empty() {
        ui.add_space(3.0);
        theme::text(
            ui,
            gettext(locale, "Source unknown"),
            theme::regular(11.0),
            palette.dim.gamma_multiply(fade),
        );
    }
    for (verb, credit) in [
        (
            gettext(locale, "Uploaded by"),
            attribution.uploader.as_ref(),
        ),
        (gettext(locale, "Made by"), attribution.maker.as_ref()),
    ] {
        let Some(credit) = credit else {
            continue;
        };
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            theme::text(
                ui,
                verb,
                theme::regular(11.0),
                palette.dim.gamma_multiply(fade),
            );
            let label = egui::RichText::new(&credit.name)
                .font(theme::semibold(11.0))
                .color(palette.accent.gamma_multiply(fade));
            let response = ui.add(egui::Label::new(label).sense(Sense::click()));
            if response.hovered() {
                ui.ctx().set_cursor_icon(if credit.url.is_some() {
                    egui::CursorIcon::PointingHand
                } else {
                    egui::CursorIcon::Default
                });
            }
            if response.clicked()
                && let Some(url) = &credit.url
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        });
    }
    if !lyrics.song_writers.is_empty() {
        ui.add_space(5.0);
        theme::text(
            ui,
            gettext(locale, "Written by {names}")
                .replace("{names}", &lyrics.song_writers.join(", ")),
            theme::regular(11.0),
            palette.dim.gamma_multiply(fade),
        );
    }
}

/// The romanisation, joined by its own word markers when the source gave
/// them, since it can split words where the original text does not.
fn joined_transliteration(syllables: &[crate::lyrics::Syllable]) -> Option<String> {
    joined_field_owned(
        syllables,
        |syllable| syllable.transliterated.as_deref(),
        |syllable| {
            syllable
                .transliterated_part_of_word
                .unwrap_or(syllable.part_of_word)
        },
    )
}

fn joined_field_owned(
    syllables: &[crate::lyrics::Syllable],
    field: impl Fn(&crate::lyrics::Syllable) -> Option<&str>,
    joins_next: impl Fn(&crate::lyrics::Syllable) -> bool,
) -> Option<String> {
    let mut text = String::new();
    let mut previous_joined = None;
    for syllable in syllables {
        let Some(part) = field(syllable).filter(|part| !part.trim().is_empty()) else {
            continue;
        };
        if previous_joined == Some(false) {
            text.push(' ');
        }
        text.push_str(part.trim());
        previous_joined = Some(joins_next(syllable));
    }
    (!text.is_empty()).then_some(text)
}

/// How bright the brightest of the picture may stay behind the words, so a
/// white preset reads like the dimmed art does.
#[cfg(feature = "milkdrop")]
const BACKDROP_GLOW: f32 = 0.2;
/// The dimming's limits: even a dark preset's sparks stay this far under the
/// white of the words, and a bright one is never lost altogether.
#[cfg(feature = "milkdrop")]
const BACKDROP_DIM: std::ops::RangeInclusive<f32> = 0.2..=0.32;

/// How much of the picture's brightness to keep, for one this bright.
#[cfg(feature = "milkdrop")]
fn backdrop_dim(glow: f32) -> f32 {
    (BACKDROP_GLOW / glow.max(0.01)).clamp(*BACKDROP_DIM.start(), *BACKDROP_DIM.end())
}

/// MilkDrop filling `rect`, dimmed so the words stay clear whatever it draws.
/// `false` leaves the art: there is no picture yet, or none to be had.
#[cfg(feature = "milkdrop")]
fn milkdrop_backdrop(app: &mut App, ui: &mut egui::Ui, rect: Rect) -> bool {
    use crate::milkdrop::pane::{Picture, UV};
    if !app.milkdrop_behind_lyrics() {
        return false;
    }
    let ctx = ui.ctx().clone();
    let pixels = rect.size() * ctx.pixels_per_point();
    let picture = app.milkdrop_picture(&ctx, [pixels.x, pixels.y]);
    let Picture::Frame(texture) = picture else {
        if picture == Picture::Waiting {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            // No MilkDrop to be had: as if the art was never clicked.
            app.actions.push(Action::LeaveImmersive);
        }
        return false;
    };
    app.immersive_arrived();
    let dim = ctx.animate_value_with_time(
        egui::Id::new("lyrics-backdrop-dim"),
        backdrop_dim(app.milkdrop_glow()),
        crate::motion::seconds(&ctx, 0.5),
    );
    let tint = Color32::from_gray((dim * 255.0).round() as u8);
    ui.painter()
        .with_clip_rect(rect)
        .image(texture, rect, UV, tint);
    if app.now_playing().is_some_and(|now| now.playing) {
        theme::visualiser_frame(&ctx, Some(app.milkdrop_pane_fps()));
    }
    true
}

/// MilkDrop alone, edge to edge and at full brightness, under the root of the
/// window so that the player bar comes and goes over it without resizing it.
/// Returns whether the controls show.
#[cfg(feature = "milkdrop")]
pub fn immersive(app: &mut App, ui: &mut egui::Ui) -> bool {
    use crate::milkdrop::pane::{Picture, UV};
    let ctx = ui.ctx().clone();
    let rect = ctx.viewport_rect();
    ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
    let pixels = rect.size() * ctx.pixels_per_point();
    match app.milkdrop_picture(&ctx, [pixels.x, pixels.y]) {
        Picture::Frame(texture) => {
            ui.painter().image(texture, rect, UV, Color32::WHITE);
        }
        Picture::Waiting => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        Picture::None => app.actions.push(Action::LeaveImmersive),
    }
    if app.now_playing().is_some_and(|now| now.playing) {
        theme::visualiser_frame(&ctx, Some(app.milkdrop_pane_fps()));
    }
    let moved = ctx.input(|input| input.pointer.delta() != egui::Vec2::ZERO);
    let now = ctx.input(|input| input.time);
    let left = app.immersive_controls(moved, now);
    match left {
        Some(left) => ctx.request_repaint_after(std::time::Duration::from_secs_f64(left)),
        None => ctx.set_cursor_icon(egui::CursorIcon::None),
    }
    left.is_some()
}

/// Everything in immersive mode that is not a control: any click there brings
/// the view back.
#[cfg(feature = "milkdrop")]
pub fn immersive_click(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new())
        .show(ui, |ui| {
            let rect = ui.max_rect();
            if ui
                .interact(rect, ui.id().with("immersive"), Sense::click())
                .clicked()
            {
                app.actions.push(Action::LeaveImmersive);
            }
        });
}

/// The cover is the way into immersive mode, if there is MilkDrop to go to.
fn cover_opens_immersive(app: &mut App, ui: &egui::Ui, cover: Rect, art: bool) {
    #[cfg(feature = "milkdrop")]
    if art
        && ui
            .interact(cover, ui.id().with("lyrics-cover"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        app.actions.push(Action::EnterImmersive);
    }
    #[cfg(not(feature = "milkdrop"))]
    let _ = (app, ui, cover, art);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn syllable(
        transliterated: Option<&str>,
        part_of_word: bool,
        transliterated_part_of_word: Option<bool>,
    ) -> crate::lyrics::Syllable {
        crate::lyrics::Syllable {
            transliterated: transliterated.map(str::to_owned),
            part_of_word,
            transliterated_part_of_word,
            ..crate::lyrics::Syllable::default()
        }
    }

    #[test]
    fn transliteration_joins_by_its_own_markers() {
        let syllables = [
            syllable(Some("ka"), false, Some(true)),
            syllable(Some("na"), false, Some(false)),
        ];
        assert_eq!(joined_transliteration(&syllables).as_deref(), Some("kana"));
    }

    #[test]
    fn transliteration_falls_back_to_the_word_marker() {
        let syllables = [
            syllable(Some("Shi"), true, None),
            syllable(Some("ro"), false, None),
        ];
        assert_eq!(joined_transliteration(&syllables).as_deref(), Some("Shiro"));
    }

    #[test]
    fn transliteration_markers_can_differ_from_the_original() {
        let syllables = [
            syllable(Some("a"), true, Some(false)),
            syllable(Some("b"), true, Some(false)),
        ];
        assert_eq!(joined_transliteration(&syllables).as_deref(), Some("a b"));
    }

    #[test]
    fn empty_transliterations_are_skipped() {
        let syllables = [
            syllable(Some("  "), false, None),
            syllable(None, false, None),
            syllable(Some("ka"), false, None),
        ];
        assert_eq!(joined_transliteration(&syllables).as_deref(), Some("ka"));
        assert_eq!(joined_transliteration(&[]), None);
        assert_eq!(
            joined_transliteration(&[syllable(Some(" "), false, None)]),
            None
        );
    }
}
