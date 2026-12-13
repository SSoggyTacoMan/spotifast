//! The lyrics settings window, Spicy Lyrics' own: categories on the left,
//! their settings on the right, opened from the gear in every lyrics view.
//! Everything Settings → Lyrics holds, sorted so each part is easy to find.

use egui::{Align, Color32, Frame, Layout, Margin, Sense, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::settings::{LyricsBackground, LyricsStyle, SyllableMerge};
use crate::theme::{self, Icon};

use super::super::widgets;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Category {
    #[default]
    Look,
    Motion,
    Background,
    Content,
    Playback,
}

fn id() -> egui::Id {
    egui::Id::unique("lyrics-settings-window")
}

/// Opens the window, on the first category it was left on.
pub fn open(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(id().with("open"), true));
}

/// Draws the window while it is open.
pub fn show(app: &mut App, ctx: &egui::Context) {
    let open = ctx.data(|data| data.get_temp::<bool>(id().with("open")).unwrap_or(false));
    if !open {
        return;
    }
    let palette = app.palette;
    let locale = app.locale;
    let mut category = ctx.data(|data| data.get_temp::<Category>(id()).unwrap_or_default());
    let screen = ctx.content_rect();
    let size = vec2(
        (screen.width() - 80.0).clamp(460.0, 780.0),
        (screen.height() - 80.0).clamp(380.0, 580.0),
    );
    let (fill, rail, line) = if palette.dark {
        (
            Color32::from_rgb(24, 24, 27),
            Color32::from_white_alpha(6),
            Color32::from_white_alpha(22),
        )
    } else {
        (
            Color32::from_rgb(250, 250, 251),
            Color32::from_black_alpha(8),
            Color32::from_black_alpha(26),
        )
    };
    let modal = egui::Modal::new(id())
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(
            Frame::new()
                .fill(fill)
                .stroke(egui::Stroke::new(1.0, line))
                .corner_radius(18)
                .inner_margin(Margin::same(0))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 18],
                    blur: 48,
                    spread: 0,
                    color: Color32::from_black_alpha(140),
                }),
        )
        .show(ctx, |ui| {
            theme::apply_local(ui, &palette);
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            let nav = egui::Rect::from_min_size(whole.min, vec2(196.0, size.y));
            let body = egui::Rect::from_min_max(egui::pos2(nav.right(), whole.top()), whole.max);
            ui.painter().rect_filled(
                nav,
                egui::CornerRadius {
                    nw: 18,
                    sw: 18,
                    ne: 0,
                    se: 0,
                },
                rail,
            );
            // The categories, one under the other.
            let mut list = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(nav.shrink2(vec2(10.0, 16.0)))
                    .layout(Layout::top_down(Align::Min)),
            );
            list.spacing_mut().item_spacing.y = 4.0;
            list.horizontal(|ui| {
                ui.add_space(10.0);
                theme::text(
                    ui,
                    gettext(locale, "Lyrics settings"),
                    theme::bold(16.0),
                    palette.text,
                );
            });
            list.add_space(14.0);
            for (choice, icon, label) in [
                (Category::Look, Icon::Sparkles, gettext(locale, "Look")),
                (
                    Category::Motion,
                    Icon::AudioLines,
                    gettext(locale, "Motion"),
                ),
                (
                    Category::Background,
                    Icon::Monitor,
                    gettext(locale, "Background"),
                ),
                (Category::Content, Icon::Mic, gettext(locale, "Content")),
                (
                    Category::Playback,
                    Icon::Clock,
                    gettext(locale, "Timing and window"),
                ),
            ] {
                if nav_item(&mut list, &palette, icon, &label, category == choice) {
                    category = choice;
                }
            }
            // Under the categories: back to Spicy Lyrics' defaults in one tap.
            list.add_space(12.0);
            if theme::soft_button(
                &mut list,
                &palette,
                Some(Icon::Refresh),
                &gettext(locale, "Reset to Spicy Lyrics defaults"),
                false,
            )
            .clicked()
            {
                app.settings.reset_lyrics_to_defaults();
                app.actions.push(Action::SettingsChanged);
            }
            // The close button, at the body's top right.
            let close = egui::Rect::from_min_size(
                egui::pos2(body.right() - 46.0, body.top() + 12.0),
                vec2(32.0, 32.0),
            );
            let mut close_ui = ui.new_child(egui::UiBuilder::new().max_rect(close));
            if theme::icon_button(
                &mut close_ui,
                Icon::X,
                18.0,
                palette.secondary,
                palette.text,
                &gettext(locale, "Close"),
            )
            .clicked()
            {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(id().with("open"), false));
            }
            // The chosen category's settings.
            let mut changed = false;
            let mut page_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(egui::Rect::from_min_max(
                        egui::pos2(body.left() + 24.0, body.top() + 18.0),
                        egui::pos2(body.right() - 24.0, body.bottom() - 12.0),
                    ))
                    .layout(Layout::top_down(Align::Min)),
            );
            egui::ScrollArea::vertical()
                .id_salt("lyrics-settings-page")
                .auto_shrink([false, false])
                .show(&mut page_ui, |ui| {
                    ui.set_width(ui.available_width() - 8.0);
                    changed |= page(app, ui, &palette, category);
                });
            if changed {
                app.actions.push(Action::SettingsChanged);
            }
        });
    ctx.data_mut(|data| data.insert_temp(id(), category));
    if modal.should_close() {
        ctx.data_mut(|data| data.insert_temp(id().with("open"), false));
    }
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
    let lit = ui
        .ctx()
        .animate_bool_with_time(response.id, chosen || response.hovered(), 0.12);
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
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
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
    let reduced = app.motion.reduced();
    let s = &mut app.settings;
    match category {
        Category::Look => {
            heading(ui, palette, &gettext(locale, "Look"));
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
                        .position(|style| *style == s.lyrics_style);
                    if let Some(i) = widgets::segmented(
                        ui,
                        palette,
                        egui::Id::unique("lyrics-style-choice"),
                        &labels,
                        chosen,
                        reduced,
                    ) {
                        s.lyrics_style = LyricsStyle::ALL[i];
                        changed = true;
                    }
                },
            );
            row(
                ui,
                palette,
                &gettext(locale, "Lyrics size"),
                &gettext(locale, "Relative size of lyrics text."),
                |ui| {
                    changed |= percent(ui, &mut s.lyrics_font_size, 60..=200);
                },
            );
            row(
                ui,
                palette,
                &gettext(locale, "Line spacing"),
                &gettext(locale, "Gap between lines as a percentage of the default."),
                |ui| {
                    changed |= percent(ui, &mut s.lyrics_line_spacing, 50..=200);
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
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Duet padding"),
                &gettext(locale, "Step duet lines in from the singer's side."),
                &mut s.lyrics_duet_padding,
            );
        }
        Category::Motion => {
            heading(ui, palette, &gettext(locale, "Motion"));
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Smooth scrolling"),
                &gettext(locale, "Glide between lines instead of springing to them."),
                &mut s.lyrics_smooth_scroll,
            );
            row(
                ui,
                palette,
                &gettext(locale, "Early scroll"),
                &gettext(locale, "Move to the next line before it starts sounding."),
                |ui| {
                    let mut ms = s.lyrics_early_scroll_ms.min(800);
                    if ui
                        .add(
                            egui::Slider::new(&mut ms, 0..=800)
                                .step_by(50.0)
                                .suffix(" ms"),
                        )
                        .changed()
                    {
                        s.lyrics_early_scroll_ms = ms;
                        changed = true;
                    }
                },
            );
            row(
                ui,
                palette,
                &gettext(locale, "Merge syllables"),
                &gettext(locale, "Animate whole words instead of each syllable."),
                |ui| {
                    let labels: Vec<String> = SyllableMerge::ALL
                        .iter()
                        .map(|mode| mode.label(locale).to_string())
                        .collect();
                    let chosen = SyllableMerge::ALL
                        .iter()
                        .position(|mode| *mode == s.lyrics_syllable_merge);
                    if let Some(i) = widgets::segmented(
                        ui,
                        palette,
                        egui::Id::unique("lyrics-merge-choice"),
                        &labels,
                        chosen,
                        reduced,
                    ) {
                        s.lyrics_syllable_merge = SyllableMerge::ALL[i];
                        changed = true;
                    }
                },
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Syllable pace"),
                &gettext(
                    locale,
                    "Stretch each syllable's motion over its own length.",
                ),
                &mut s.lyrics_syllable_pace,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Background vocal pop-out"),
                &gettext(locale, "Background vocals rise as they are sung."),
                &mut s.lyrics_background_pop,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Original word motion"),
                &gettext(locale, "Spicy's original, gentler word lift."),
                &mut s.lyrics_original_word_motion,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Keep overlapping lines"),
                &gettext(locale, "Keep a line lit while the next one starts over it."),
                &mut s.lyrics_keep_overlapping_lines,
            );
        }
        Category::Background => {
            heading(ui, palette, &gettext(locale, "Background"));
            subheading(ui, palette, &gettext(locale, "Lyrics view"));
            row(
                ui,
                palette,
                &gettext(locale, "Background"),
                &gettext(
                    locale,
                    "Dynamic (Kawarp) swirls the cover art in time with the music. Artist image uses the artist's photo, or the cover when there isn't one. None leaves the window's own colour.",
                ),
                |ui| {
                    let current = s.lyrics_background;
                    egui::ComboBox::from_id_salt("lyrics-background")
                        .selected_text(current.label(locale))
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            for choice in LyricsBackground::ALL {
                                if ui
                                    .selectable_label(current == choice, choice.label(locale))
                                    .clicked()
                                {
                                    s.lyrics_background = choice;
                                    changed = true;
                                }
                            }
                        });
                },
            );
            let still = matches!(
                s.lyrics_background,
                LyricsBackground::Artist | LyricsBackground::Cover
            );
            ui.add_enabled_ui(still, |ui| {
                row(
                    ui,
                    palette,
                    &gettext(locale, "Image blur"),
                    &gettext(
                        locale,
                        "Softens the Artist image and Cover art backgrounds.",
                    ),
                    |ui| {
                        let mut blur = s.lyrics_background_blur.min(40);
                        if ui
                            .add(egui::Slider::new(&mut blur, 0..=40).suffix(" px"))
                            .changed()
                        {
                            s.lyrics_background_blur = blur;
                            changed = true;
                        }
                    },
                );
            });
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
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Low performance"),
                &gettext(
                    locale,
                    "No blur, glow or background motion, for slower machines.",
                ),
                &mut s.lyrics_low_performance,
            );
        }
        Category::Content => {
            heading(ui, palette, &gettext(locale, "Content"));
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
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Credits"),
                &gettext(locale, "Show the lyrics source and credits at the end."),
                &mut s.lyrics_show_credits,
            );
            changed |= toggle(
                ui,
                palette,
                &gettext(locale, "Refined credits"),
                &gettext(
                    locale,
                    "Show the credits as quiet type close under the last line, dim until the song is sung.",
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
        }
        Category::Playback => {
            heading(ui, palette, &gettext(locale, "Timing and window"));
            row(
                ui,
                palette,
                &gettext(locale, "Timing offset"),
                &gettext(
                    locale,
                    "Shift lyrics timing earlier or later to match audio.",
                ),
                |ui| {
                    let mut offset = s.lyrics_offset_ms.clamp(-500, 500);
                    if ui
                        .add(
                            egui::Slider::new(&mut offset, -500..=500)
                                .step_by(25.0)
                                .suffix(" ms"),
                        )
                        .changed()
                    {
                        s.lyrics_offset_ms = offset;
                        changed = true;
                    }
                },
            );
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
                        if theme::soft_button(ui, palette, None, &gettext(locale, "Reset"), false)
                            .clicked()
                            && *ms != 0
                        {
                            wanted = Some(0);
                        }
                        if ui
                            .add_enabled_ui(*ms < limit, |ui| {
                                theme::soft_button(ui, palette, None, "+", false)
                            })
                            .inner
                            .clicked()
                        {
                            wanted = Some(ms + TRACK_OFFSET_STEP_MS);
                        }
                        theme::text(
                            ui,
                            offset_label(*ms),
                            theme::medium(13.0),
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
                &gettext(locale, "Seek fade compensation"),
                &gettext(
                    locale,
                    "Start the line's fade early after a seek, so it lands on time.",
                ),
                &mut s.lyrics_seek_fade_compensation,
            );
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
            ui.add_space(12.0);
            if let Some((key, ms)) = song_offset.take() {
                app.actions.push(Action::SetLyricsTrackOffset { key, ms });
            }
            if theme::pill_button(ui, palette, &gettext(locale, "All settings…"), false).clicked()
            {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(id().with("open"), false));
                app.actions.push(Action::Open(crate::model::Page::Settings));
            }
        }
    }
    changed
}

/// How far one press of the song offset's − or + moves it. BitChord's
/// `LyricsOffsetSheet.kt` uses the same step.
const TRACK_OFFSET_STEP_MS: i32 = 100;

/// A song offset as seconds with its sign, "+0.3 s", or "0.0 s" for none.
fn offset_label(ms: i32) -> String {
    let seconds = f64::from(ms) / 1000.0;
    match ms {
        0 => "0.0 s".into(),
        ..0 => format!("\u{2212}{:.1} s", -seconds),
        _ => format!("+{seconds:.1} s"),
    }
}

/// A group's name inside a category, Spicy's Lyrics View and Now Playing
/// Sidebar.
fn subheading(ui: &mut egui::Ui, palette: &theme::Palette, title: &str) {
    ui.add_space(8.0);
    theme::text(ui, title, theme::semibold(14.0), palette.secondary);
    ui.add_space(6.0);
}

fn heading(ui: &mut egui::Ui, palette: &theme::Palette, title: &str) {
    ui.add_space(4.0);
    theme::text(ui, title, theme::bold(22.0), palette.text);
    ui.add_space(10.0);
}

/// A setting: its name and what it does on the left, `control` on the right.
fn row(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    title: &str,
    detail: &str,
    control: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(
            palette
                .surface
                .gamma_multiply(if palette.dark { 0.8 } else { 1.0 }),
        )
        .corner_radius(12)
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Sides::new().shrink_left().spacing(12.0).show(
                ui,
                |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        theme::text(ui, title, theme::medium(14.0), palette.text);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(detail)
                                    .font(theme::regular(12.0))
                                    .color(palette.secondary),
                            )
                            .wrap(),
                        );
                    });
                },
                |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        control(ui);
                    });
                },
            );
        });
    ui.add_space(6.0);
}

fn toggle(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    title: &str,
    detail: &str,
    on: &mut bool,
) -> bool {
    let mut changed = false;
    row(ui, palette, title, detail, |ui| {
        changed = widgets::switch(ui, palette, title, on).changed();
    });
    changed
}

fn percent(ui: &mut egui::Ui, value: &mut u32, range: std::ops::RangeInclusive<u32>) -> bool {
    let mut shown = (*value).clamp(*range.start(), *range.end());
    let moved = ui
        .add(
            egui::Slider::new(&mut shown, range)
                .step_by(5.0)
                .suffix("%"),
        )
        .changed();
    if moved {
        *value = shown;
    }
    moved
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
