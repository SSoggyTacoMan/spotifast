//! The lyrics settings window, Spicy Lyrics' own: categories on the left,
//! their settings on the right, opened from the gear in every lyrics view.
//! Everything Settings → Lyrics holds, sorted so each part is easy to find.

use egui::{Align, Color32, Frame, Layout, Margin, Sense, vec2};

use crate::app::App;
use crate::i18n::{gettext, ngettext};
use crate::model::{Action, Dialog};
use crate::settings::{
    LYRICS_CACHE_DAYS, LineMotion, LyricsBackground, LyricsStyle, NowPlayingAlbum, PinnedCredits,
    ReleaseYear, RomanizationDisplay, StaticScroll, SyllableMerge, ViewControlsPosition,
};
use crate::theme::{self, Icon};

use super::super::widgets;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Category {
    #[default]
    Text,
    Motion,
    Languages,
    Background,
    Timing,
    Layout,
    Sources,
    Troubleshooting,
}

impl Category {
    const ALL: [Self; 8] = [
        Self::Text,
        Self::Motion,
        Self::Languages,
        Self::Background,
        Self::Timing,
        Self::Layout,
        Self::Sources,
        Self::Troubleshooting,
    ];

    fn title(self, locale: crate::i18n::Locale) -> String {
        match self {
            Self::Text => gettext(locale, "Text"),
            // Translators: How the words of a song move as they are sung.
            Self::Motion => gettext(locale, "Motion"),
            Self::Languages => gettext(locale, "Languages"),
            Self::Background => gettext(locale, "Background"),
            Self::Timing => gettext(locale, "Timing"),
            Self::Layout => gettext(locale, "Layout"),
            Self::Sources => gettext(locale, "Sources"),
            Self::Troubleshooting => gettext(locale, "Troubleshooting"),
        }
        .to_string()
    }

    fn icon(self) -> Icon {
        match self {
            Self::Text => Icon::Mic,
            Self::Motion => Icon::AudioLines,
            Self::Languages => Icon::Languages,
            Self::Background => Icon::Image,
            Self::Timing => Icon::Clock,
            Self::Layout => Icon::LayoutPanelTop,
            Self::Sources => Icon::ListMusic,
            Self::Troubleshooting => Icon::Settings,
        }
    }
}

fn id() -> egui::Id {
    egui::Id::unique("lyrics-settings-window")
}

/// Opens the window, on the first category it was left on.
pub fn open(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(id().with("open"), true));
}

/// Set by the demo's `lyrics-settings` surfaces: the category to open the
/// window on, plus one, at the next frame.
#[cfg(feature = "demo")]
pub static DEMO_OPEN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Where the category called `name` is, in English and lower case; the first
/// for any other name.
#[cfg(any(test, feature = "demo"))]
fn named(name: &str) -> usize {
    Category::ALL
        .iter()
        .position(|each| each.title(crate::i18n::Locale::English).to_lowercase() == name)
        .unwrap_or(0)
}

/// The categories the demo can open the window on, by surface name.
#[cfg(feature = "demo")]
pub fn demo_open(category: &str) {
    let index = named(category);
    DEMO_OPEN.store(index as u8 + 1, std::sync::atomic::Ordering::Relaxed);
}

/// Opens the window on the category the demo calls `category`, for this
/// context only, so tests running side by side do not race.
#[cfg(test)]
pub fn open_on(ctx: &egui::Context, category: &str) {
    let category = Category::ALL[named(category)];
    open(ctx);
    ctx.data_mut(|data| data.insert_temp(id(), category));
}

/// Draws the window while it is open.
pub fn show(app: &mut App, ctx: &egui::Context) {
    #[cfg(feature = "demo")]
    {
        let asked = DEMO_OPEN.swap(0, std::sync::atomic::Ordering::Relaxed);
        if let Some(category) = asked.checked_sub(1) {
            open(ctx);
            let category = Category::ALL[usize::from(category).min(Category::ALL.len() - 1)];
            ctx.data_mut(|data| data.insert_temp(id(), category));
        }
    }
    let open = ctx.data(|data| data.get_temp::<bool>(id().with("open")).unwrap_or(false));
    crate::ui::return_focus(ctx, id(), open);
    // Asked while closed too, so the next opening starts from there. It
    // comes in from part way, since from nothing it blinks, and goes at once.
    let arrived = ctx.animate_bool_with_time(
        id().with("arrive"),
        open,
        crate::motion::seconds(ctx, if open { 0.18 } else { 0.0 }),
    );
    let arrived: f32 = egui::lerp(0.35..=1.0, arrived);
    if !open {
        return;
    }
    // The window's light cards are lighter than the usual controls already.
    let palette = if app.palette.dark {
        app.palette.on_card()
    } else {
        app.palette
    };
    let locale = app.locale;
    let mut category = ctx.data(|data| data.get_temp::<Category>(id()).unwrap_or_default());
    let mut query = ctx.data(|data| data.get_temp::<String>(query_id()).unwrap_or_default());
    // Holding the eye fades the window away to show the lyrics behind it,
    // as Spicy's peek does; dragging a slider does too, keeping its row.
    let held = ctx.data(|data| data.get_temp::<bool>(id().with("peek")).unwrap_or(false));
    let dragged_row = ctx.data_mut(|data| {
        let row = data.get_temp::<egui::Id>(peek_row_id());
        data.remove::<egui::Id>(peek_row_id());
        row
    });
    ctx.data_mut(|data| match dragged_row {
        Some(row) => {
            data.insert_temp(kept_row_id(), row);
        }
        None => data.remove::<egui::Id>(kept_row_id()),
    });
    let peek = ctx.animate_bool_with_time(
        id().with("peek-fade"),
        held || dragged_row.is_some(),
        crate::motion::seconds(ctx, 0.15),
    );
    let shown = (1.0 - peek) * arrived;
    let screen = ctx.content_rect();
    let size = vec2(
        (screen.width() - 80.0).clamp(520.0, 880.0),
        (screen.height() - 80.0).clamp(400.0, 640.0),
    );
    let (base, rail, line) = if palette.dark {
        (
            Color32::from_rgb(22, 22, 25),
            Color32::from_white_alpha(5),
            Color32::from_white_alpha(20),
        )
    } else {
        (
            Color32::from_rgb(250, 250, 251),
            Color32::from_black_alpha(7),
            Color32::from_black_alpha(24),
        )
    };
    // A wash of the playing cover's colour, as Spicy's panel takes its
    // backdrop from the song.
    let fill = app
        .now_playing_tint()
        .map_or(base, |tint| super::super::blend(base, tint, 0.16));
    let modal = egui::Modal::new(id())
        .area(egui::Modal::default_area(id()).fade_in(false))
        .backdrop_color(Color32::from_black_alpha((150.0 * shown) as u8))
        .frame(
            Frame::new()
                .fill(fill.gamma_multiply(shown))
                .stroke(egui::Stroke::new(1.0, line.gamma_multiply(shown)))
                .corner_radius(20)
                .inner_margin(Margin::same(0))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 18],
                    blur: 48,
                    spread: 0,
                    color: Color32::from_black_alpha((140.0 * shown) as u8),
                }),
        )
        .show(ctx, |ui| {
            theme::apply_local(ui, &palette);
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            let nav_width = if size.x < 640.0 {
                NARROW_NAV
            } else {
                NAV_WIDTH
            };
            let nav = egui::Rect::from_min_size(whole.min, vec2(nav_width, size.y));
            let body = egui::Rect::from_min_max(egui::pos2(nav.right(), whole.top()), whole.max);
            ui.painter().rect_filled(
                nav,
                egui::CornerRadius {
                    nw: 20,
                    sw: 20,
                    ne: 0,
                    se: 0,
                },
                rail.gamma_multiply(shown),
            );
            // The title, the search field and the categories, one under the
            // other.
            let mut list = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(nav.shrink2(vec2(16.0, 22.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            list.multiply_opacity(shown);
            list.spacing_mut().item_spacing.y = 4.0;
            list.horizontal(|ui| {
                ui.add_space(4.0);
                // Takes its place in the row, so the row centres it on the name.
                let (icon, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
                theme::paint_icon(ui, Icon::Sparkles, icon, 15.0, palette.secondary);
                theme::text(ui, "Spicy Lyrics", theme::medium(13.0), palette.secondary);
            });
            list.horizontal(|ui| {
                ui.add_space(4.0);
                theme::text(
                    ui,
                    gettext(locale, "Settings"),
                    theme::bold(24.0),
                    palette.text,
                );
            });
            list.add_space(14.0);
            search_field(
                &mut list,
                &palette,
                &gettext(locale, "Search settings"),
                &mut query,
            );
            list.add_space(10.0);
            let searching = !query.trim().is_empty();
            // Scrolls, so Reset stays reachable in the smallest window.
            egui::ScrollArea::vertical()
                .id_salt("lyrics-settings-nav")
                .show(&mut list, |list| {
                    for choice in Category::ALL {
                        if nav_item(
                            list,
                            &palette,
                            choice.icon(),
                            &choice.title(locale),
                            !searching && category == choice,
                        ) {
                            category = choice;
                            query.clear();
                        }
                    }
                    // Under the categories, apart from them: back to Spicy Lyrics'
                    // defaults in one tap.
                    list.add_space(8.0);
                    let divider = list.cursor().top();
                    list.painter().hline(
                        list.max_rect().x_range(),
                        divider,
                        egui::Stroke::new(1.0, line),
                    );
                    list.add_space(10.0);
                    if nav_item(
                        list,
                        &palette,
                        Icon::Refresh,
                        &gettext(locale, "Reset to defaults"),
                        false,
                    ) {
                        app.settings.reset_lyrics_to_defaults();
                        app.actions.push(Action::SettingsChanged);
                    }
                });
            // The eye and the close button, at the body's top right.
            let close = egui::Rect::from_min_size(
                egui::pos2(body.right() - 54.0, body.top() + 20.0),
                vec2(36.0, 36.0),
            );
            let mut close_ui = ui.new_child(egui::UiBuilder::new().max_rect(close));
            close_ui.multiply_opacity(shown);
            if round_button(&mut close_ui, &palette, Icon::X, &gettext(locale, "Close")).clicked() {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(id().with("open"), false));
            }
            let eye = close.translate(vec2(-46.0, 0.0));
            let mut eye_ui = ui.new_child(egui::UiBuilder::new().max_rect(eye));
            // The eye stays while it is held, so it only follows the opening.
            eye_ui.multiply_opacity(arrived);
            let peeking = round_button(
                &mut eye_ui,
                &palette,
                Icon::Eye,
                &gettext(locale, "Hold to see the lyrics"),
            )
            .is_pointer_button_down_on();
            ui.ctx()
                .data_mut(|data| data.insert_temp(id().with("peek"), peeking));
            // The chosen category's settings, or every match while searching.
            let mut changed = false;
            let mut page_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_max(
                        egui::pos2(body.left() + 32.0, body.top() + 22.0),
                        egui::pos2(body.right() - 20.0, body.bottom() - 4.0),
                    ))
                    .layout(Layout::top_down(Align::Min)),
            );
            page_ui.multiply_opacity(shown);
            ui.ctx().data_mut(|data| {
                data.insert_temp(query_id(), query.trim().to_lowercase());
                data.insert_temp(id().with("hits"), 0u32);
            });
            let title = if searching {
                gettext(locale, "Results").to_string()
            } else {
                category.title(locale)
            };
            page_ui.horizontal(|ui| {
                theme::text(ui, title, theme::bold(26.0), palette.text);
            });
            page_ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .id_salt("lyrics-settings-page")
                .auto_shrink([false, false])
                .show(&mut page_ui, |ui| {
                    ui.set_width(ui.available_width() - 12.0);
                    if searching {
                        for each in Category::ALL {
                            changed |= page(app, ui, &palette, each);
                        }
                        let hits = ui
                            .ctx()
                            .data(|data| data.get_temp::<u32>(id().with("hits")).unwrap_or(0));
                        if hits == 0 {
                            ui.add_space(24.0);
                            theme::text(
                                ui,
                                gettext(locale, "No settings match your search."),
                                theme::regular(14.0),
                                palette.secondary,
                            );
                        }
                    } else {
                        changed |= page(app, ui, &palette, category);
                    }
                    ui.add_space(20.0);
                });
            if changed {
                app.actions.push(Action::SettingsChanged);
            }
        });
    ctx.data_mut(|data| {
        data.insert_temp(id(), category);
        data.insert_temp(query_id(), query);
    });
    if modal.should_close() {
        ctx.data_mut(|data| data.insert_temp(id().with("open"), false));
    }
}

/// Where a slider being dragged leaves its row's id for the next frame.
fn peek_row_id() -> egui::Id {
    id().with("peek-row")
}

/// The row a slider drag keeps in full while the rest of the window fades.
fn kept_row_id() -> egui::Id {
    id().with("peek-keep")
}

/// The category list's width.
const NAV_WIDTH: f32 = 236.0;
/// The same in the smallest window, so its rows keep room for a drop-down.
const NARROW_NAV: f32 = 184.0;

/// Where the search field's text is kept between frames; while drawing a
/// page it holds the lowercase query the rows are matched against.
fn query_id() -> egui::Id {
    id().with("query")
}

/// The search field at the top of the category list.
fn search_field(ui: &mut egui::Ui, palette: &theme::Palette, hint: &str, query: &mut String) {
    let fill = if palette.dark {
        Color32::from_white_alpha(8)
    } else {
        Color32::from_black_alpha(6)
    };
    Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, palette.outline))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                theme::paint_icon(ui, Icon::Search, icon, 15.0, palette.secondary);
                ui.add(
                    egui::TextEdit::singleline(query)
                        .hint_text(egui::RichText::new(hint).color(palette.dim))
                        .frame(egui::Frame::NONE)
                        .font(theme::regular(13.5))
                        .align(egui::Align2::LEFT_CENTER)
                        .desired_width(f32::INFINITY),
                );
            });
        });
}

/// A category in the window's list: rounded, lit while chosen or hovered.
fn nav_item(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    icon: Icon,
    label: &str,
    chosen: bool,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    let lit = ui.ctx().animate_bool_with_time(
        response.id,
        chosen || response.hovered(),
        crate::motion::seconds(ui.ctx(), 0.12),
    );
    if lit > 0.0 {
        let alpha = if chosen { 1.0 } else { 0.55 * lit };
        ui.painter()
            .rect_filled(rect, 10, palette.surface_hover.gamma_multiply(alpha));
    }
    let color = if chosen {
        palette.text
    } else {
        palette.secondary
    };
    theme::paint_icon(
        ui,
        icon,
        egui::Rect::from_center_size(rect.left_center() + vec2(20.0, 0.0), vec2(18.0, 18.0)),
        17.0,
        color,
    );
    ui.painter().text(
        rect.left_center() + vec2(40.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        theme::medium(13.5),
        color,
    );
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, chosen, label));
    theme::focus_ring(ui, &response);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// A round icon button over the page: the eye and the close cross.
fn round_button(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    icon: Icon,
    label: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    let lit = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered(),
        crate::motion::seconds(ui.ctx(), 0.12),
    );
    let back = if palette.dark {
        Color32::from_white_alpha((14.0 + 14.0 * lit) as u8)
    } else {
        Color32::from_black_alpha((8.0 + 10.0 * lit) as u8)
    };
    ui.painter().circle_filled(rect.center(), 18.0, back);
    theme::paint_icon(
        ui,
        icon,
        rect,
        18.0,
        palette.secondary.lerp_to_gamma(palette.text, lit),
    );
    theme::focus_ring(ui, &response);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
}

/// One category's settings; whether any changed.
fn page(app: &mut App, ui: &mut egui::Ui, palette: &theme::Palette, category: Category) -> bool {
    let locale = app.locale;
    let mut changed = false;
    // The playing song's own offset: where it is stored, and its value.
    let song = app.now_playing().map(|now| {
        let key = app.lyrics_offset_key(&now);
        let ms = app.lyrics_track_offsets.get(&key);
        (key, ms)
    });
    let mut song_offset = None;
    let song_source = app
        .now_playing()
        .and_then(|now| app.lyrics_track_source(&now).map(str::to_owned));
    let mut song_source_choice = None;
    let translate_to = crate::lyrics::translate::target(app.lyrics_translate_to());
    let mut translate_choice = None;
    let mut translate_setup = false;
    let reduced = app.motion.reduced();
    let lyrics_shown = song.is_some() && app.lyrics_uri == app.now_playing().map(|now| now.uri);
    // Clear forgets a saved answer, which `ReloadLyrics` only does once one
    // is showing; during a load or after a failure it would do nothing.
    let lyrics_loaded = lyrics_shown && matches!(app.lyrics, crate::model::Loadable::Loaded(_));
    let s = &mut app.settings;
    let button = |ui: &mut egui::Ui, label: &str, enabled: bool| {
        ui.add_enabled_ui(enabled, |ui| {
            theme::soft_button(ui, palette, None, label, false)
        })
        .inner
        .clicked()
    };
    match category {
        Category::Text => {
            subheading(ui, palette, "");
            changed |= slider(
                ui,
                palette,
                &gettext(locale, "Lyrics size"),
                &gettext(locale, "Relative size of lyrics text."),
                &mut s.lyrics_font_size,
                60..=200,
                5.0,
                "%",
            );
            changed |= slider(
                ui,
                palette,
                &gettext(locale, "Line spacing"),
                &gettext(locale, "Gap between lines as a percentage of the default."),
                &mut s.lyrics_line_spacing,
                50..=200,
                5.0,
                "%",
            );
            if theme::has_system_lyrics_face() {
                changed |= toggle(
                    ui,
                    palette,
                    &gettext(locale, "Use system font"),
                    &gettext(
                        locale,
                        "Set the lyrics in San Francisco. Off uses Inter, like the rest of RustiSpot.",
                    ),
                    &mut s.lyrics_system_font,
                );
            }
            subheading(ui, palette, &gettext(locale, "Style"));
            row(
                ui,
                palette,
                &gettext(locale, "Style"),
                &gettext(locale, "Spring bounces each word; Bloom glows them in."),
                |ui| {
                    let labels: Vec<String> = LyricsStyle::ALL
                        .iter()
                        .map(|style| style.label(locale).to_string())
                        .collect();
                    let chosen = LyricsStyle::ALL
                        .iter()
                        .position(|style| *style == s.lyrics_style)
                        .unwrap_or(0);
                    if let Some(i) = widgets::segmented(
                        ui,
                        palette,
                        egui::Id::unique("lyrics-style-choice"),
                        &labels,
                        Some(chosen),
                        reduced,
                    ) {
                        s.lyrics_style = LyricsStyle::ALL[i];
                        changed = true;
                    }
                },
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Glow"),
                &gettext(locale, "Soft light around sung words and interlude dots."),
                &mut s.lyrics_glow,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Distance blur"),
                &gettext(
                    locale,
                    "Blur lines more the further they are from the sung one.",
                ),
                &mut s.lyrics_distance_blur,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Fade away previous lines"),
                &gettext(locale, "Sung lines fade out in full screen."),
                &mut s.lyrics_minimal_mode,
            );
            subheading(ui, palette, &gettext(locale, "Singers"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Indent duet lines"),
                &gettext(
                    locale,
                    "Leave more room beside each singer's lines, so it is clear who sings.",
                ),
                &mut s.lyrics_duet_padding,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Switch sides with the singer"),
                &gettext(
                    locale,
                    "Each change of singer moves to the other side. Off moves only lines marked as the second singer's.",
                ),
                &mut s.lyrics_alternate_sides,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Background vocals in brackets"),
                &gettext(
                    locale,
                    "Words in brackets at the start or end of a synced line show as its background vocals.",
                ),
                &mut s.lyrics_bracket_vocals,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Hide background vocals until sung"),
                &gettext(locale, "They open under their line when it is sung."),
                &mut s.lyrics_background_pop,
            );
            subheading(ui, palette, &gettext(locale, "Credits"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Credits"),
                &gettext(locale, "Show the lyrics source and credits at the end."),
                &mut s.lyrics_show_credits,
            );
            ui.add_enabled_ui(s.lyrics_show_credits, |ui| {
                changed |= toggle(
                    ui,
                    palette,
                    &gettext(locale, "Quiet credits"),
                    &gettext(
                        locale,
                        "Keep the credits small and dim under the last line until it is sung.",
                    ),
                    &mut s.lyrics_refined_credits,
                );
                changed |= toggle(
                    ui,
                    palette,
                    &gettext(locale, "Credits follow the last singer"),
                    &gettext(
                        locale,
                        "Place the credits on the side of the last duet line.",
                    ),
                    &mut s.lyrics_credits_follow_last_line,
                );
                changed |= toggle(
                    ui,
                    palette,
                    &gettext(locale, "Loading time"),
                    &gettext(
                        locale,
                        "Say under the credits how long the lyrics took to load, and whether they were already saved.",
                    ),
                    &mut s.lyrics_load_stats,
                );
                row(
                    ui,
                    palette,
                    &gettext(locale, "Pinned credits"),
                    &gettext(
                        locale,
                        "Keep the credits at the bottom of the lyrics while they scroll.",
                    ),
                    |ui| {
                        let labels: Vec<String> = PinnedCredits::ALL
                            .iter()
                            .map(|choice| choice.label(locale).to_string())
                            .collect();
                        let chosen = PinnedCredits::ALL
                            .iter()
                            .position(|choice| *choice == s.lyrics_pinned_credits)
                            .unwrap_or(0);
                        if let Some(i) = choice(ui, "lyrics-pinned-credits", &gettext(locale, "Pinned credits"), &labels, chosen) {
                            s.lyrics_pinned_credits = PinnedCredits::ALL[i];
                            changed = true;
                        }
                    },
                );
            });
        }
        Category::Motion => {
            subheading(ui, palette, &gettext(locale, "Words"));
            row(
                ui,
                palette,
                &gettext(locale, "Animate whole words"),
                &gettext(
                    locale,
                    "Light up a word in one go instead of syllable by syllable.",
                ),
                |ui| {
                    let labels: Vec<String> = SyllableMerge::ALL
                        .iter()
                        .map(|mode| mode.label(locale).to_string())
                        .collect();
                    let chosen = SyllableMerge::ALL
                        .iter()
                        .position(|mode| *mode == s.lyrics_syllable_merge)
                        .unwrap_or(0);
                    if let Some(i) = choice(
                        ui,
                        "lyrics-merge-choice",
                        &gettext(locale, "Animate whole words"),
                        &labels,
                        chosen,
                    ) {
                        s.lyrics_syllable_merge = SyllableMerge::ALL[i];
                        changed = true;
                    }
                },
            );
            // Bloom still splits a held word into timed letters with
            // merging off, and pace still shapes that fill, so the
            // toggle stays live in every merge mode.
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Follow each syllable's timing"),
                &gettext(
                    locale,
                    "In long held words, letters light up as each syllable is sung, not at one even pace.",
                ),
                &mut s.lyrics_syllable_pace,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Gentler word motion"),
                &gettext(
                    locale,
                    "Words grow and lift a little less, as in Spicy Lyrics on desktop.",
                ),
                &mut s.lyrics_original_word_motion,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Keep overlapping lines"),
                &gettext(
                    locale,
                    "Keep a line that ends while the one above it is still being sung on screen, dimmed.",
                ),
                &mut s.lyrics_keep_overlapping_lines,
            );
            subheading(ui, palette, &gettext(locale, "Scrolling"));
            row(
                ui,
                palette,
                &gettext(locale, "Between lines"),
                &gettext(
                    locale,
                    "Spicy moves on as a line starts. Handover moves in the pause before it, so the line is in place when it is sung.",
                ),
                |ui| {
                    let labels: Vec<String> = LineMotion::ALL
                        .iter()
                        .map(|motion| motion.label(locale).to_string())
                        .collect();
                    let chosen = LineMotion::ALL
                        .iter()
                        .position(|motion| *motion == s.lyrics_line_motion);
                    if let Some(i) = widgets::segmented(
                        ui,
                        palette,
                        egui::Id::unique("lyrics-line-motion-choice"),
                        &labels,
                        chosen,
                        reduced,
                    ) {
                        s.lyrics_line_motion = LineMotion::ALL[i];
                        changed = true;
                    }
                },
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Smooth scrolling"),
                &gettext(
                    locale,
                    "A spring moves the lyrics, carrying its speed into the next line.",
                ),
                &mut s.lyrics_smooth_scroll,
            );
            let mut ms = s.lyrics_early_scroll_ms.min(800);
            if slider(
                ui,
                palette,
                &gettext(locale, "Early scroll"),
                &gettext(locale, "Move to the next line before it starts sounding."),
                &mut ms,
                0..=800,
                50.0,
                " ms",
            ) {
                s.lyrics_early_scroll_ms = ms;
                changed = true;
            }
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Current line at the top"),
                &gettext(
                    locale,
                    "Keep the line being sung near the top, so more of what's next fits.",
                ),
                &mut s.lyrics_line_at_top,
            );
            let mut follow = s.lyrics_static_scroll == StaticScroll::Basic;
            if toggle(
                ui,
                palette,
                &gettext(locale, "Auto-scroll unsynced lyrics"),
                &gettext(
                    locale,
                    "Scroll lyrics without timing evenly through the song. They can drift from the singing.",
                ),
                &mut follow,
            ) {
                s.lyrics_static_scroll = if follow {
                    StaticScroll::Basic
                } else {
                    StaticScroll::Off
                };
                changed = true;
            }
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Back to the current line button"),
                &gettext(
                    locale,
                    "Show a button back to the sung line after you scroll away from it.",
                ),
                &mut s.lyrics_scroll_to_active,
            );
        }
        Category::Languages => {
            subheading(ui, palette, &gettext(locale, "Translations"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Translations"),
                &gettext(
                    locale,
                    "Show translations and romanisations under the words.",
                ),
                &mut s.lyrics_show_translations,
            );
            ui.add_enabled_ui(s.lyrics_show_translations, |ui| {
                row(
                    ui,
                    palette,
                    &gettext(locale, "Romanisation"),
                    &gettext(
                        locale,
                        "Show a line's romanisation in place of its words, or as a smaller row under them.",
                    ),
                    |ui| {
                        let labels: Vec<String> = RomanizationDisplay::ALL
                            .iter()
                            .map(|choice| choice.label(locale).to_string())
                            .collect();
                        let chosen = RomanizationDisplay::ALL
                            .iter()
                            .position(|choice| *choice == s.lyrics_romanization_display)
                            .unwrap_or(0);
                        if let Some(i) = choice(ui, "lyrics-romanization", &gettext(locale, "Romanisation"), &labels, chosen) {
                            s.lyrics_romanization_display = RomanizationDisplay::ALL[i];
                            changed = true;
                        }
                    },
                );
            });
            let mut translate = s.lyrics_translate;
            if toggle(
                ui,
                palette,
                &gettext(locale, "Translate lyrics"),
                &gettext(
                    locale,
                    "Translate each song as its lyrics load, with DeepL or Google and your own key.",
                ),
                &mut translate,
            ) {
                translate_choice = Some(translate);
            }
            row(
                ui,
                palette,
                &gettext(locale, "Translation service"),
                // Translators: {service} is DeepL or Google Cloud Translation and
                // {language} a language's own name.
                &gettext(locale, "{service}, into {language}.")
                    .replace("{service}", s.lyrics_translator.name())
                    .replace("{language}", translate_to.name),
                |ui| {
                    translate_setup |=
                        theme::soft_button(ui, palette, None, &gettext(locale, "Change…"), false)
                            .clicked();
                },
            );
            ui.add_enabled_ui(s.lyrics_translate, |ui| {
                row(
                    ui,
                    palette,
                    &gettext(locale, "Translated lines"),
                    &gettext(
                        locale,
                        "In place of the words, a translation is timed by the line, not by the word.",
                    ),
                    |ui| {
                        let labels: Vec<String> = RomanizationDisplay::ALL
                            .iter()
                            .map(|choice| choice.label(locale).to_string())
                            .collect();
                        let chosen = RomanizationDisplay::ALL
                            .iter()
                            .position(|choice| *choice == s.lyrics_translation_display)
                            .unwrap_or(0);
                        if let Some(i) = choice(ui, "lyrics-translation", &gettext(locale, "Translated lines"), &labels, chosen) {
                            s.lyrics_translation_display = RomanizationDisplay::ALL[i];
                            changed = true;
                        }
                    },
                );
            });
        }
        Category::Background => {
            subheading(ui, palette, &gettext(locale, "Lyrics view"));
            row(
                ui,
                palette,
                &gettext(locale, "Background"),
                &gettext(
                    locale,
                    "Dynamic swirls the cover art in time with the music. Artist image uses the artist's photo, or the cover when there isn't one. None leaves the window's own colour.",
                ),
                |ui| {
                    let labels: Vec<String> = LyricsBackground::ALL
                        .iter()
                        .map(|choice| choice.label(locale).to_string())
                        .collect();
                    let chosen = LyricsBackground::ALL
                        .iter()
                        .position(|choice| *choice == s.lyrics_background)
                        .unwrap_or(0);
                    if let Some(i) = choice(
                        ui,
                        "lyrics-background",
                        &gettext(locale, "Background"),
                        &labels,
                        chosen,
                    ) {
                        s.lyrics_background = LyricsBackground::ALL[i];
                        changed = true;
                    }
                },
            );
            let still = matches!(
                s.lyrics_background,
                LyricsBackground::Artist | LyricsBackground::Cover
            );
            let mut blur = s.lyrics_background_blur.min(40);
            if ui
                .add_enabled_ui(still, |ui| {
                    slider(
                        ui,
                        palette,
                        &gettext(locale, "Image blur"),
                        &gettext(
                            locale,
                            "Softens the Artist image and Cover art backgrounds.",
                        ),
                        &mut blur,
                        0..=40,
                        1.0,
                        " px",
                    )
                })
                .inner
            {
                s.lyrics_background_blur = blur;
                changed = true;
            }
            subheading(ui, palette, &gettext(locale, "Now Playing panel"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Animated background"),
                &gettext(
                    locale,
                    "Show the lyrics background behind the Now Playing panel.",
                ),
                &mut s.now_playing_background,
            );
            subheading(ui, palette, &gettext(locale, "Canvas and cover"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Spotify Canvas"),
                &gettext(
                    locale,
                    "Play the song's Canvas behind the lyrics, in Now Playing and in full screen.",
                ),
                &mut s.lyrics_canvas,
            );
            let mut canvas_blur = s.lyrics_canvas_blur.min(100);
            if ui
                .add_enabled_ui(s.lyrics_canvas && !s.lyrics_low_performance, |ui| {
                    slider(
                        ui,
                        palette,
                        &gettext(locale, "Canvas blur"),
                        &gettext(
                            locale,
                            "How soft the Canvas is. Below 100% the video itself plays behind the lyrics.",
                        ),
                        &mut canvas_blur,
                        0..=100,
                        1.0,
                        "%",
                    )
                })
                .inner
            {
                s.lyrics_canvas_blur = canvas_blur;
                changed = true;
            }
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "MilkDrop backdrop"),
                &gettext(
                    locale,
                    "Show MilkDrop instead of the Spicy background behind full-screen lyrics.",
                ),
                &mut s.lyrics_milkdrop,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Cover ambience"),
                &gettext(
                    locale,
                    "The cover's colour glowing in from the left of the player bar.",
                ),
                &mut s.cover_ambience,
            );
        }
        Category::Timing => {
            subheading(ui, palette, "");
            let mut offset = s.lyrics_offset_ms.clamp(-500, 500);
            if slider(
                ui,
                palette,
                &gettext(locale, "Timing offset"),
                &gettext(
                    locale,
                    "Shift lyrics timing earlier or later to match audio.",
                ),
                &mut offset,
                -500..=500,
                25.0,
                " ms",
            ) {
                s.lyrics_offset_ms = offset;
                changed = true;
            }
            if let Some((key, ms)) = &song {
                row(
                    ui,
                    palette,
                    &gettext(locale, "This song"),
                    &gettext(
                        locale,
                        "Timing for this song only, added to the offset above. Positive shows the words earlier.",
                    ),
                    |ui| {
                        let limit = crate::settings::TrackOffsets::LIMIT_MS;
                        let mut wanted = None;
                        if ui
                            .add_enabled_ui(*ms != 0, |ui| {
                                theme::soft_button(
                                    ui,
                                    palette,
                                    None,
                                    &gettext(locale, "Reset"),
                                    false,
                                )
                            })
                            .inner
                            .clicked()
                        {
                            wanted = Some(0);
                        }
                        ui.add_space(6.0);
                        if ui
                            .add_enabled_ui(*ms < limit, |ui| {
                                theme::soft_button(ui, palette, None, "+", false)
                            })
                            .inner
                            .clicked()
                        {
                            wanted = Some(ms + TRACK_OFFSET_STEP_MS);
                        }
                        let (readout, _) = ui.allocate_exact_size(vec2(58.0, 28.0), Sense::hover());
                        ui.painter().text(
                            readout.center(),
                            egui::Align2::CENTER_CENTER,
                            offset_label(*ms),
                            theme::semibold(13.5),
                            if *ms == 0 {
                                palette.secondary
                            } else {
                                palette.text
                            },
                        );
                        if ui
                            .add_enabled_ui(*ms > -limit, |ui| {
                                theme::soft_button(ui, palette, None, "\u{2212}", false)
                            })
                            .inner
                            .clicked()
                        {
                            wanted = Some(ms - TRACK_OFFSET_STEP_MS);
                        }
                        if let Some(ms) = wanted {
                            song_offset = Some((key.clone(), ms));
                        }
                    },
                );
            }
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Start tapped lines early"),
                &gettext(
                    locale,
                    "Playback starts just before the line, so its first word isn't lost as the sound fades in.",
                ),
                &mut s.lyrics_seek_fade_compensation,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Timing keys"),
                &gettext(
                    locale,
                    "Shift+[ shows the playing song's words later and Shift+] earlier, while lyrics are on screen.",
                ),
                &mut s.lyrics_timing_keys,
            );
        }
        Category::Layout => {
            subheading(ui, palette, &gettext(locale, "Lyrics view"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Highlight on hover"),
                &gettext(
                    locale,
                    "Light up the line under the pointer. A click still plays from it.",
                ),
                &mut s.lyrics_hover_highlight,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "No lyrics notice"),
                &gettext(
                    locale,
                    "Say so when a song has no lyrics. Errors show either way.",
                ),
                &mut s.lyrics_no_lyrics_notice,
            );
            subheading(ui, palette, &gettext(locale, "Song details"));
            row(
                ui,
                palette,
                &gettext(locale, "Release year"),
                &gettext(
                    locale,
                    "Show the year the song came out beside its artists.",
                ),
                |ui| {
                    let labels: Vec<String> = ReleaseYear::ALL
                        .iter()
                        .map(|choice| choice.label(locale).to_string())
                        .collect();
                    let chosen = ReleaseYear::ALL
                        .iter()
                        .position(|choice| *choice == s.lyrics_release_year)
                        .unwrap_or(0);
                    if let Some(i) = choice(
                        ui,
                        "lyrics-release-year",
                        &gettext(locale, "Release year"),
                        &labels,
                        chosen,
                    ) {
                        s.lyrics_release_year = ReleaseYear::ALL[i];
                        changed = true;
                    }
                },
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Lyric line in the player bar"),
                &gettext(
                    locale,
                    "Show the line being sung under the song. Looks up lyrics for every song you play.",
                ),
                &mut s.lyrics_line_in_player_bar,
            );
            subheading(ui, palette, &gettext(locale, "Now Playing panel"));
            row(
                ui,
                palette,
                &gettext(locale, "Album"),
                &gettext(
                    locale,
                    "Show the song's album under its artists, as a link to the album.",
                ),
                |ui| {
                    let labels: Vec<String> = NowPlayingAlbum::ALL
                        .iter()
                        .map(|choice| choice.label(locale).to_string())
                        .collect();
                    let chosen = NowPlayingAlbum::ALL
                        .iter()
                        .position(|choice| *choice == s.lyrics_now_playing_album)
                        .unwrap_or(0);
                    if let Some(i) = choice(
                        ui,
                        "lyrics-now-playing-album",
                        &gettext(locale, "Album"),
                        &labels,
                        chosen,
                    ) {
                        s.lyrics_now_playing_album = NowPlayingAlbum::ALL[i];
                        changed = true;
                    }
                },
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Lyrics card"),
                &gettext(locale, "Show the lyrics card in the Now Playing panel."),
                &mut s.now_playing_lyrics_card,
            );
            ui.add_enabled_ui(s.now_playing_lyrics_card, |ui| {
                changed |= toggle(
                    ui,
                    palette,
                    &gettext(locale, "Hide when there are no lyrics"),
                    &gettext(locale, "Leave the card out for songs without lyrics."),
                    &mut s.now_playing_hide_empty_card,
                );
            });
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Swipe the cover to skip"),
                &gettext(
                    locale,
                    "Experimental. Drag the cover sideways to skip to the next or previous song, in Now Playing and full screen.",
                ),
                &mut s.lyrics_cover_swipe,
            );
            subheading(ui, palette, &gettext(locale, "Window"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "In-window full screen"),
                &gettext(
                    locale,
                    "Fill the application window instead of entering the system's full screen.",
                ),
                &mut s.lyrics_windowed_fullscreen,
            );
            row(
                ui,
                palette,
                &gettext(locale, "View controls position"),
                &gettext(
                    locale,
                    "Where the Lyrics view's buttons sit, above or below the words.",
                ),
                |ui| {
                    let labels: Vec<String> = ViewControlsPosition::ALL
                        .iter()
                        .map(|choice| choice.label(locale).to_string())
                        .collect();
                    let chosen = ViewControlsPosition::ALL
                        .iter()
                        .position(|choice| *choice == s.lyrics_view_controls_position)
                        .unwrap_or(0);
                    if let Some(i) = choice(
                        ui,
                        "lyrics-view-controls-position",
                        &gettext(locale, "View controls position"),
                        &labels,
                        chosen,
                    ) {
                        s.lyrics_view_controls_position = ViewControlsPosition::ALL[i];
                        changed = true;
                    }
                },
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Timeline outside the cover"),
                &gettext(
                    locale,
                    "In full screen, keep the progress bar under the cover, always in view, instead of with the controls. Compact mode keeps it with the controls.",
                ),
                &mut s.lyrics_timeline_outside_cover,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Show the queue when a song has no lyrics"),
                &gettext(
                    locale,
                    "In full screen, open Up Next in place of the lyrics. It closes again on the next song with lyrics.",
                ),
                &mut s.lyrics_queue_when_no_lyrics,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Volume slider"),
                &gettext(locale, "Show a volume control in full screen's player."),
                &mut s.lyrics_volume_slider,
            );
            end_group(ui, palette);
            if !searching(ui) {
                ui.add_space(6.0);
                if theme::pill_button(ui, palette, &gettext(locale, "All settings…"), false)
                    .clicked()
                {
                    ui.ctx()
                        .data_mut(|data| data.insert_temp(id().with("open"), false));
                    app.actions.push(Action::Open(crate::model::Page::Settings));
                }
            }
        }
        Category::Sources => {
            subheading(ui, palette, "");
            if !searching(ui) {
                // The group's card starts here, so the note takes a row's padding.
                Frame::new()
                    .inner_margin(Margin::symmetric(18, 12))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(gettext(
                                    locale,
                                    "Synced local lyrics take priority. Otherwise, the most precise timing wins. For equal timing, the higher source wins.",
                                ))
                                .font(theme::regular(12.5))
                                .color(palette.secondary),
                            )
                            .wrap(),
                        );
                    });
            }
            changed |= sources_page(ui, palette, locale, s);
            if let Some((key, _)) = &song {
                use crate::lyrics::sources::Source;
                row(
                    ui,
                    palette,
                    &gettext(locale, "Source for this song"),
                    &gettext(
                        locale,
                        "Ask only this source for the playing song's lyrics. Auto follows your source order.",
                    ),
                    |ui| {
                        let mut labels = vec![gettext(locale, "Auto").into_owned()];
                        labels.extend(Source::ALL.iter().map(|source| source.name().to_owned()));
                        let chosen = song_source
                            .as_deref()
                            .and_then(Source::from_id)
                            .and_then(|source| Source::ALL.iter().position(|&each| each == source))
                            .map_or(0, |at| at + 1);
                        if let Some(at) = choice(
                            ui,
                            "lyrics-song-source",
                            &gettext(locale, "Source for this song"),
                            &labels,
                            chosen,
                        ) {
                            song_source_choice = Some((
                                key.clone(),
                                at.checked_sub(1).map(|at| Source::ALL[at].id().to_owned()),
                            ));
                        }
                    },
                );
            }
            subheading(ui, palette, &gettext(locale, "Saved lyrics"));
            row(
                ui,
                palette,
                &gettext(locale, "Keep lyrics for"),
                &gettext(
                    locale,
                    "How long saved lyrics are used before RustiSpot looks them up again. Older ones still fill in while a source is down.",
                ),
                |ui| {
                    let labels: Vec<String> = LYRICS_CACHE_DAYS
                        .iter()
                        .map(|&days| {
                            ngettext(locale, "{count} day", "{count} days", days)
                                .replace("{count}", &days.to_string())
                        })
                        .collect();
                    let chosen = LYRICS_CACHE_DAYS
                        .iter()
                        .position(|&days| days == s.lyrics_cache_days)
                        .unwrap_or(2);
                    if let Some(i) = choice(
                        ui,
                        "lyrics-cache-days",
                        &gettext(locale, "Keep lyrics for"),
                        &labels,
                        chosen,
                    ) {
                        s.lyrics_cache_days = LYRICS_CACHE_DAYS[i];
                        changed = true;
                    }
                },
            );
            row(
                ui,
                palette,
                &gettext(locale, "Clear saved lyrics"),
                &gettext(
                    locale,
                    "Delete all saved lyrics. Each song looks its lyrics up again the next time it plays.",
                ),
                |ui| {
                    if button(ui, &gettext(locale, "Clear"), true) {
                        app.actions
                            .push(Action::ShowDialog(Dialog::ConfirmClearLyrics));
                    }
                },
            );
        }
        Category::Troubleshooting => {
            subheading(ui, palette, &gettext(locale, "Performance"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Fewer effects"),
                &gettext(
                    locale,
                    "No blur, glow or background motion, for slower machines.",
                ),
                &mut s.lyrics_low_performance,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Pause with the music"),
                &gettext(
                    locale,
                    "The background and the Canvas hold their frame while the music is paused.",
                ),
                &mut s.lyrics_pause_with_music,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Limit frame rate"),
                &gettext(
                    locale,
                    "Draw the lyrics and background less often to save battery. It helps most on 120 Hz screens.",
                ),
                &mut s.lyrics_fps_cap_enabled,
            );
            let mut fps = s
                .lyrics_fps_cap
                .clamp(super::frame::MIN_FPS_CAP, super::frame::MAX_FPS_CAP);
            if ui
                .add_enabled_ui(s.lyrics_fps_cap_enabled, |ui| {
                    slider(
                        ui,
                        palette,
                        &gettext(locale, "Frame rate"),
                        &gettext(locale, "Frames per second while the limit is on."),
                        &mut fps,
                        super::frame::MIN_FPS_CAP..=super::frame::MAX_FPS_CAP,
                        5.0,
                        " FPS",
                    )
                })
                .inner
            {
                s.lyrics_fps_cap = fps;
                changed = true;
            }
            subheading(ui, palette, &gettext(locale, "Something wrong?"));
            row(
                ui,
                palette,
                &gettext(locale, "Look up this song again"),
                &gettext(
                    locale,
                    "Forget what is saved for the playing song and ask every source again.",
                ),
                |ui| {
                    if button(ui, &gettext(locale, "Look up"), lyrics_loaded) {
                        app.actions.push(Action::ReloadLyrics);
                    }
                },
            );
            row(
                ui,
                palette,
                &gettext(locale, "Refresh this song's lyrics"),
                &gettext(
                    locale,
                    "For lyrics that look stuck. They load again from the saved copy.",
                ),
                |ui| {
                    if button(ui, &gettext(locale, "Refresh"), lyrics_shown) {
                        app.actions.push(Action::ResetLyrics);
                    }
                },
            );
            row(
                ui,
                palette,
                &gettext(locale, "Copy details for a bug report"),
                &gettext(
                    locale,
                    "The version, the song, where its lyrics came from and these settings. No account details are included.",
                ),
                |ui| {
                    if button(ui, &gettext(locale, "Copy"), true) {
                        let info = app.lyrics_debug_info();
                        app.actions.push(Action::CopyText(info));
                    }
                },
            );
        }
    }
    // After the pages, so a choice made on any of them, or in the search
    // results, is applied.
    if let Some((key, ms)) = song_offset.take() {
        app.actions.push(Action::SetLyricsTrackOffset { key, ms });
    }
    if let Some((key, source)) = song_source_choice.take() {
        app.actions
            .push(Action::SetLyricsTrackSource { key, source });
    }
    end_group(ui, palette);
    if let Some(on) = translate_choice {
        app.actions.push(Action::TranslateLyrics(on));
    }
    if translate_setup {
        app.actions.push(Action::OpenTranslationSetup);
    }
    changed
}

/// The Sources page's cards, one per source in the listener's order: its
/// place, name and sync types on, its switch, a move up and down, and a
/// chip per sync type it can give.
fn sources_page(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    s: &mut crate::settings::Settings,
) -> bool {
    use crate::lyrics::sources::{SourcePolicy, order_ids};
    let policy = SourcePolicy::from_settings(s);
    let mut order = policy.order().to_vec();
    let mut changed = false;
    for (place, &source) in policy.order().iter().enumerate() {
        let kinds = policy.kinds(source);
        let summary = if kinds.is_empty() {
            gettext(locale, "No sync type on").into_owned()
        } else {
            kinds
                .iter()
                .map(|kind| kind.label(locale).into_owned())
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let title = format!("{}. {}", place + 1, source.name());
        // Search finds a sync type that is switched off too: its chip is here.
        let searched = source.kinds().iter().fold(summary.clone(), |text, kind| {
            format!("{text} {}", kind.label(locale))
        });
        if !shown(ui, &title, &searched) {
            continue;
        }
        // Scoped by source, so a control keeps focus as its card moves.
        ui.push_id(source.id(), |ui| {
            card(ui, palette, false, |ui| {
                text_and_control(ui, palette, &title, &summary, STACK_WIDTH, |ui| {
                    changed |= source_controls(ui, palette, locale, s, source, &mut order, place);
                });
                changed |= source_sync_types(ui, palette, locale, s, source, &kinds);
            })
        });
    }
    if changed && order != policy.order() {
        s.lyrics_source_order = order_ids(&order);
    }
    changed
}

fn source_controls(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    s: &mut crate::settings::Settings,
    source: crate::lyrics::sources::Source,
    order: &mut [crate::lyrics::sources::Source],
    place: usize,
) -> bool {
    let last = order.len().saturating_sub(1);
    let mut changed = false;
    let mut on = !s.lyrics_sources_off.iter().any(|id| id == source.id());
    if widgets::switch(ui, palette, source.name(), &mut on).changed() {
        s.lyrics_sources_off.retain(|id| id != source.id());
        if !on {
            s.lyrics_sources_off.push(source.id().to_owned());
        }
        changed = true;
    }
    let down = gettext(locale, "Move down");
    if ui
        .add_enabled_ui(place < last, |ui| {
            round_button(ui, palette, Icon::ChevronDown, &down)
        })
        .inner
        .clicked()
    {
        order.swap(place, place + 1);
        changed = true;
    }
    let up = gettext(locale, "Move up");
    if ui
        .add_enabled_ui(place > 0, |ui| {
            round_button(ui, palette, Icon::ChevronUp, &up)
        })
        .inner
        .clicked()
    {
        order.swap(place, place - 1);
        changed = true;
    }
    changed
}

fn source_sync_types(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    s: &mut crate::settings::Settings,
    source: crate::lyrics::sources::Source,
    kinds: &[crate::settings::LyricsSyncKind],
) -> bool {
    let mut changed = false;
    if source.kinds().len() > 1 {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for &kind in source.kinds() {
                let on = kinds.contains(&kind);
                if theme::soft_button(ui, palette, None, &kind.label(locale), on).clicked() {
                    let off = s
                        .lyrics_sync_types_off
                        .entry(source.id().to_owned())
                        .or_default();
                    if on {
                        off.push(kind);
                    } else {
                        off.retain(|each| *each != kind);
                    }
                    if off.is_empty() {
                        s.lyrics_sync_types_off.remove(source.id());
                    }
                    changed = true;
                }
            }
        });
    }
    changed
}

/// How far one press of the song offset's − or + moves it. BitChord's
/// `LyricsOffsetSheet.kt` uses the same step.
pub(super) const TRACK_OFFSET_STEP_MS: i32 = 100;

/// A song offset as seconds with its sign, "+0.3 s", or "0.0 s" for none.
pub(super) fn offset_label(ms: i32) -> String {
    let seconds = f64::from(ms) / 1000.0;
    match ms {
        0 => "0.0 s".into(),
        ..0 => format!("\u{2212}{:.1} s", -seconds),
        _ => format!("+{seconds:.1} s"),
    }
}

/// A group's name inside a category, as Spicy's Text, Style and Lines.
/// Left out while searching, when the rows from every category mix.
/// Its rows share one card, as in Spicy, with a hairline between them.
/// With no name, the group is the one its category's title already names.
fn subheading(ui: &mut egui::Ui, palette: &theme::Palette, title: &str) {
    end_group(ui, palette);
    if searching(ui) {
        return;
    }
    ui.add_space(14.0);
    if !title.is_empty() {
        theme::text(ui, title, theme::semibold(13.0), palette.secondary);
        ui.add_space(8.0);
    }
    let background = ui.painter().add(egui::Shape::Noop);
    let top = ui.cursor().top();
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            group_id(),
            Group {
                background,
                top,
                bottom: top,
                rows: 0,
            },
        );
    });
}

/// The card a subheading's rows are drawn on: painted behind them once the
/// last row is known, so it fits however many the search left.
#[derive(Clone, Copy)]
struct Group {
    background: egui::layers::ShapeIdx,
    top: f32,
    bottom: f32,
    rows: u32,
}

fn group_id() -> egui::Id {
    id().with("group")
}

/// A card's fill and edge, for a group or a row of its own.
fn card_colors(palette: &theme::Palette) -> (Color32, Color32) {
    if palette.dark {
        (Color32::from_white_alpha(9), Color32::from_white_alpha(14))
    } else {
        (Color32::from_black_alpha(5), Color32::from_black_alpha(12))
    }
}

/// Paints the open group's card behind its rows and closes it.
fn end_group(ui: &mut egui::Ui, palette: &theme::Palette) {
    let Some(group) = ui.ctx().data_mut(|data| {
        let group = data.get_temp::<Group>(group_id());
        data.remove::<Group>(group_id());
        group
    }) else {
        return;
    };
    if group.rows == 0 {
        return;
    }
    let (fill, stroke) = card_colors(palette);
    let rect = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), group.top..=group.bottom);
    ui.painter().set(
        group.background,
        egui::epaint::RectShape::new(
            rect,
            CARD_RADIUS,
            fill,
            egui::Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        ),
    );
    ui.add_space(8.0);
}

const CARD_RADIUS: u8 = 14;

/// The lowercase search query, or empty when not searching.
fn query(ui: &egui::Ui) -> String {
    ui.ctx()
        .data(|data| data.get_temp::<String>(query_id()).unwrap_or_default())
}

fn searching(ui: &egui::Ui) -> bool {
    !query(ui).is_empty()
}

/// Whether a row matches the search, counting it when it does; every
/// row matches while nothing is searched.
fn shown(ui: &egui::Ui, title: &str, detail: &str) -> bool {
    let query = query(ui);
    if query.is_empty() {
        return true;
    }
    let hit = title.to_lowercase().contains(&query) || detail.to_lowercase().contains(&query);
    if hit {
        ui.ctx().data_mut(|data| {
            let hits = data.get_temp_mut_or_default::<u32>(id().with("hits"));
            *hits += 1;
        });
    }
    hit
}

/// A setting's place: a row of its subheading's card, under a hairline
/// when a row is above it, or a card of its own while searching. `kept`
/// rows (a dragged slider's) carry their own fill, since the group's card
/// fades with the window around them.
fn card(ui: &mut egui::Ui, palette: &theme::Palette, kept: bool, add: impl FnOnce(&mut egui::Ui)) {
    let (fill, stroke) = card_colors(palette);
    let group = ui.ctx().data(|data| data.get_temp::<Group>(group_id()));
    let Some(mut group) = group else {
        Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.0, stroke))
            .corner_radius(CARD_RADIUS)
            .inner_margin(Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui);
            });
        ui.add_space(8.0);
        return;
    };
    let top = ui.cursor().top();
    let background = ui.painter().add(egui::Shape::Noop);
    let rect = Frame::new()
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        })
        .response
        .rect;
    if group.rows > 0 {
        // Midway through the gap egui leaves between the rows.
        ui.painter().hline(
            (rect.left() + 18.0)..=(rect.right() - 18.0),
            top - ui.spacing().item_spacing.y / 2.0,
            egui::Stroke::new(1.0, stroke),
        );
    }
    if kept {
        ui.painter().set(
            background,
            egui::epaint::RectShape::filled(rect, CARD_RADIUS, fill),
        );
    }
    group.rows += 1;
    group.bottom = rect.bottom();
    ui.ctx()
        .data_mut(|data| data.insert_temp(group_id(), group));
}

/// A setting's name and what it does.
fn label(ui: &mut egui::Ui, palette: &theme::Palette, title: &str, detail: &str) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        theme::text(ui, title, theme::medium(14.5), palette.text);
        ui.add(
            egui::Label::new(
                egui::RichText::new(detail)
                    .font(theme::regular(12.5))
                    .color(palette.secondary),
            )
            .wrap(),
        );
    });
}

/// A setting: its name and what it does on the left, `control` on the right.
fn row(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    title: &str,
    detail: &str,
    control: impl FnOnce(&mut egui::Ui),
) {
    row_beside(ui, palette, title, detail, STACK_WIDTH, control);
}

/// The width under which a row's control goes below its text: a drop-down
/// beside it would leave the text a letter wide.
const STACK_WIDTH: f32 = 380.0;

/// [`row`], with `control` beside the text down to `least` points wide.
fn row_beside(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    title: &str,
    detail: &str,
    least: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    if !shown(ui, title, detail) {
        return;
    }
    card(ui, palette, false, |ui| {
        text_and_control(ui, palette, title, detail, least, control);
    });
}

fn text_and_control(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    title: &str,
    detail: &str,
    least: f32,
    control: impl FnOnce(&mut egui::Ui),
) {
    let control = |ui: &mut egui::Ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            control(ui);
        });
    };
    if ui.available_width() < least {
        label(ui, palette, title, detail);
        ui.add_space(8.0);
        ui.horizontal(control);
    } else {
        egui::Sides::new().shrink_left().spacing(20.0).show(
            ui,
            |ui| label(ui, palette, title, detail),
            control,
        );
    }
}

fn toggle(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    title: &str,
    detail: &str,
    on: &mut bool,
) -> bool {
    let mut changed = false;
    row_beside(ui, palette, title, detail, 0.0, |ui| {
        changed = widgets::switch(ui, palette, title, on).changed();
    });
    changed
}

/// A setting with a slider under its name, the whole card wide, and its
/// value beside the slider, as Spicy's Lyrics Size.
#[allow(clippy::too_many_arguments)]
fn slider<T: egui::emath::Numeric>(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    title: &str,
    detail: &str,
    value: &mut T,
    range: std::ops::RangeInclusive<T>,
    step: f64,
    suffix: &str,
) -> bool {
    if !shown(ui, title, detail) {
        return false;
    }
    let row = id().with(("slider-row", title));
    // While its slider is dragged, this row stays whole as the window fades
    // around it, so the change shows on the lyrics behind (Spicy's
    // `data-peek="row"`).
    let kept = ui
        .ctx()
        .data(|data| data.get_temp::<egui::Id>(kept_row_id()))
        == Some(row);
    let opacity = ui.opacity();
    if kept {
        ui.set_opacity(1.0);
    }
    let mut changed = false;
    let mut dragged = false;
    card(ui, palette, kept, |ui| {
        label(ui, palette, title, detail);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let readout = 72.0;
            ui.spacing_mut().slider_width = (ui.available_width() - readout).max(80.0);
            let response = ui.add(
                egui::Slider::new(value, range)
                    .step_by(step)
                    .show_value(false),
            );
            theme::name_control(ui.ctx(), &response, title);
            changed = response.changed();
            dragged = response.dragged();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                theme::text(
                    ui,
                    format!("{}{suffix}", value.to_f64()),
                    theme::semibold(13.5),
                    palette.text,
                );
            });
        });
    });
    ui.set_opacity(opacity);
    if dragged {
        ui.ctx()
            .data_mut(|data| data.insert_temp(peek_row_id(), row));
    }
    changed
}

/// A choice of a few named options, as a drop-down: Spicy's selects,
/// which stay one width however long the labels are.
fn choice(
    ui: &mut egui::Ui,
    id: &str,
    name: &str,
    labels: &[String],
    chosen: usize,
) -> Option<usize> {
    let mut picked = None;
    let combo = egui::ComboBox::from_id_salt(id)
        .selected_text(labels.get(chosen).cloned().unwrap_or_default())
        .width(190.0)
        .show_ui(ui, |ui| {
            for (i, label) in labels.iter().enumerate() {
                if ui.selectable_label(i == chosen, label).clicked() && i != chosen {
                    picked = Some(i);
                }
            }
        });
    theme::name_control(ui.ctx(), &combo.response, name);
    picked
}

#[cfg(test)]
mod tests {
    use super::offset_label;

    #[test]
    fn a_song_offset_reads_as_signed_seconds() {
        assert_eq!(offset_label(0), "0.0 s");
        assert_eq!(offset_label(300), "+0.3 s");
        assert_eq!(offset_label(-1200), "\u{2212}1.2 s");
        assert_eq!(offset_label(3000), "+3.0 s");
    }
}
