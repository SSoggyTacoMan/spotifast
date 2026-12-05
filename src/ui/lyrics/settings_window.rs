//! The lyrics settings window, Spicy Lyrics' own: categories on the left,
//! their settings on the right, opened from the gear in every lyrics view.
//! Everything Settings → Lyrics holds, sorted so each part is easy to find.

use egui::{Align, Color32, Frame, Layout, Margin, Sense, vec2};

use crate::app::App;
use crate::i18n::gettext;
use crate::model::Action;
use crate::settings::{LyricsStyle, SyllableMerge};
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
    egui::Id::new("lyrics-settings-window")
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
    let palette = theme::Palette::dark();
    let locale = app.locale;
    let mut category = ctx.data(|data| data.get_temp::<Category>(id()).unwrap_or_default());
    let screen = ctx.content_rect();
    let size = vec2(
        (screen.width() - 80.0).clamp(420.0, 760.0),
        (screen.height() - 80.0).clamp(360.0, 560.0),
    );
    let modal = egui::Modal::new(id())
        .backdrop_color(Color32::from_black_alpha(150))
        .frame(
            Frame::new()
                .fill(Color32::from_rgb(24, 24, 27))
                .stroke(egui::Stroke::new(1.0, Color32::from_white_alpha(22)))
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
            ui.set_min_size(size);
            ui.set_max_size(size);
            let mut changed = false;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                // The categories.
                Frame::new()
                    .fill(Color32::from_white_alpha(6))
                    .corner_radius(egui::CornerRadius {
                        nw: 18,
                        sw: 18,
                        ne: 0,
                        se: 0,
                    })
                    .inner_margin(Margin::symmetric(10, 16))
                    .show(ui, |ui| {
                        ui.set_width(180.0);
                        ui.set_min_height(size.y - 32.0);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            theme::text(
                                ui,
                                gettext(locale, "Lyrics settings"),
                                theme::bold(16.0),
                                palette.text,
                            );
                        });
                        ui.add_space(12.0);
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
                            if nav_item(ui, &palette, icon, &label, category == choice) {
                                category = choice;
                            }
                        }
                    });
                // The settings of the chosen category.
                ui.vertical(|ui| {
                    ui.set_width(size.x - 200.0);
                    egui::Sides::new().show(
                        ui,
                        |ui| {
                            ui.add_space(24.0);
                        },
                        |ui| {
                            ui.add_space(10.0);
                            if theme::icon_button(
                                ui,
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
                        },
                    );
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(size.y - 50.0)
                        .show(ui, |ui| {
                            Frame::new()
                                .inner_margin(Margin {
                                    left: 24,
                                    right: 24,
                                    top: 0,
                                    bottom: 20,
                                })
                                .show(ui, |ui| {
                                    changed |= page(app, ui, &palette, category);
                                });
                        });
                });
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
        let alpha = if chosen { 30.0 } else { 16.0 * lit };
        ui.painter()
            .rect_filled(rect, 10, Color32::from_white_alpha(alpha as u8));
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
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, chosen, label));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// One category's settings; whether any changed.
fn page(app: &mut App, ui: &mut egui::Ui, palette: &theme::Palette, category: Category) -> bool {
    let locale = app.locale;
    let mut changed = false;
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
                    for style in LyricsStyle::ALL.iter().rev() {
                        if theme::soft_button(
                            ui,
                            palette,
                            None,
                            &style.label(locale),
                            s.lyrics_style == *style,
                        )
                        .clicked()
                        {
                            s.lyrics_style = *style;
                            changed = true;
                        }
                    }
                },
            );
            row(
                ui,
                palette,
                &gettext(locale, "Lyrics size"),
                &gettext(locale, "Relative size of lyrics text."),
                |ui| {
                    changed |= percent(ui, palette, &mut s.lyrics_font_size, 60..=200);
                },
            );
            row(
                ui,
                palette,
                &gettext(locale, "Line spacing"),
                &gettext(locale, "Gap between lines as a percentage of the default."),
                |ui| {
                    changed |= percent(ui, palette, &mut s.lyrics_line_spacing, 50..=200);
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
                    for mode in SyllableMerge::ALL.iter().rev() {
                        if theme::soft_button(
                            ui,
                            palette,
                            None,
                            &mode.label(locale),
                            s.lyrics_syllable_merge == *mode,
                        )
                        .clicked()
                        {
                            s.lyrics_syllable_merge = *mode;
                            changed = true;
                        }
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
                &gettext(locale, "Cover ambience"),
                &gettext(
                    locale,
                    "A soft glow of the cover's colours around the cover art.",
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
        .fill(Color32::from_white_alpha(8))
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

fn percent(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
) -> bool {
    let _ = palette;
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
