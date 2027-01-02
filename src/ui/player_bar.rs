//! The now-playing bar along the bottom of the window.

use super::lyrics::cover_flight;
use super::lyrics::transport::{Glyph, Turn, animated};
use egui::emath::GuiRounding as _;
use egui::{Align, Color32, Frame, Layout, Margin, Rect, Sense, UiBuilder, Vec2, pos2, vec2};

use crate::app::{App, NowPlaying};
use crate::i18n::gettext;
use crate::model::{Action, DragTrack, Page};
use crate::motion;
use crate::player::RepeatMode;
use crate::theme::{self, Icon};
use crate::util;

use super::widgets::{PlaylistChecks, SliderEvent, thin_slider, thin_slider_at};

/// How much of the playing art's tint the bar's fill carries.
const TINT_STRENGTH: f32 = 0.12;
/// How long the bar takes to cross over to a new song's tint.
const TINT_FADE_SECONDS: f32 = 0.45;
const TINT_SESSION_ID: &str = "player-bar-tint-session";
/// The playlist checklist a saved song's check opens.
const LIKED_POPUP_ID: &str = "player-bar-liked-playlists";

/// Forget this bar's animation session while the sign-in screen is shown.
pub(crate) fn end_tint_session(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<u64>(egui::Id::unique(TINT_SESSION_ID)));
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    // With Cover Ambience on, the card carries the art's colour; tinting the
    // whole bar as well stacks two washes of the same colour.
    let tint = if app.settings.cover_ambience {
        None
    } else {
        app.now_playing_tint()
    };
    let fill = eased_fill(ui.ctx(), palette.panel, tint);
    egui::Panel::bottom("player-bar")
        .exact_size(theme::PLAYER_BAR_HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(
            Frame::new()
                .fill(fill)
                .inner_margin(Margin::symmetric(16, 0)),
        )
        .show(ui, |ui| {
            let rect = ui.max_rect();
            let now = app.now_playing();
            ui.painter().hline(
                rect.x_range(),
                rect.top() + 0.5,
                egui::Stroke::new(1.0, palette.outline),
            );
            let width = rect.width();
            let side = (width * 0.3).clamp(200.0, 420.0);
            let cy = rect.center().y;
            let left = Rect::from_min_max(rect.min, pos2(rect.left() + side, rect.bottom()));
            // The card sits under the cover and words, but its width is only
            // known once they are laid out, so its slot is reserved first.
            let ambience_slot = ui.painter().add(egui::Shape::Noop);
            let center = Rect::from_min_max(
                pos2(rect.left() + side, rect.top()),
                pos2(rect.right() - side, rect.bottom()),
            );

            // egui's cross-axis centring is unreliable across nested layouts of
            // mixed heights, so each region is placed in an explicit band that
            // is sized to its content and centred on the bar's midline.
            let content_right = now_playing_block(app, ui, left, now.as_ref());
            // The card sits in the bar as the sidebar and page sit above it:
            // the cards' gap from the window's edge and their corners. Its
            // fade runs on past the save button and is gone by its right end.
            let gap = super::CARD_GAP;
            let card = Rect::from_min_max(
                pos2(rect.left() - 16.0 + gap, cy - 36.0),
                pos2((content_right + 56.0).min(left.right()), cy + 36.0),
            );
            if let Some(shape) = cover_ambience(app, ui, card) {
                ui.painter().set(ambience_slot, shape);
            }

            transport(app, ui, now.as_ref(), center);

            let right_band =
                Rect::from_min_size(pos2(rect.right() - side, cy - 15.0), vec2(side, 30.0));
            let mut right_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(right_band)
                    .layout(Layout::right_to_left(Align::Center)),
            );
            let transport_right = center.center().x + transport_width() / 2.0;
            extras(app, &mut right_ui, now.as_ref(), transport_right);
        });
}

/// Cover Ambience: a rounded card around the cover and title, the cover's
/// colour glowing in from its left edge and fading across it, as the
/// extension draws it.
fn cover_ambience(app: &App, ui: &egui::Ui, card: Rect) -> Option<egui::Shape> {
    if !app.settings.cover_ambience {
        return None;
    }
    let colour = app
        .now_playing_art_colours()
        .and_then(|colours| colours.first())
        .map_or(Color32::TRANSPARENT, |[r, g, b]| {
            // Kept dark enough that the bar's words stay readable.
            Color32::from_rgb(*r, *g, *b).gamma_multiply(if app.palette.dark { 0.6 } else { 0.4 })
        });
    let [r, g, b, a] = colour.to_array();
    let ease = |name: &str, value: u8| {
        ui.ctx()
            .animate_value_with_time(
                egui::Id::unique(("cover-ambience", name)),
                f32::from(value),
                0.5,
            )
            .round() as u8
    };
    let shown =
        Color32::from_rgba_premultiplied(ease("r", r), ease("g", g), ease("b", b), ease("a", a));
    if shown.a() == 0 || card.width() < 40.0 {
        return None;
    }
    Some(card_fade(card, shown))
}

/// How much of `colour` the fade keeps at `t`, 0 at the left edge and 1 at
/// the right. It eases to nothing with a flat tail, so the card's right edge
/// and corners dissolve instead of ending on a visible step.
fn fade_weight(t: f32) -> f32 {
    // The colour holds behind the cover before it starts to fall away.
    const HOLD: f32 = 0.12;
    let t = ((t - HOLD) / (1.0 - HOLD)).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    1.0 - smooth
}

/// The cards' shape, with the cards' continuous corners, filled with
/// `colour` at its left edge and fading out by `fade_weight` to transparent
/// at its right. The fade is not linear, so the outline is cut into vertical
/// strips, each column carrying its own colour.
fn card_fade(rect: Rect, colour: Color32) -> egui::Shape {
    const FADE_STEPS: usize = 32;
    let outline = super::shape::outline(rect, super::CARD_RADIUS);
    let mut columns: Vec<f32> = outline.iter().map(|point| point.x).collect();
    columns.extend(
        (0..=FADE_STEPS).map(|step| rect.left() + rect.width() * step as f32 / FADE_STEPS as f32),
    );
    columns.sort_by(f32::total_cmp);
    columns.dedup_by(|a, b| (*a - *b).abs() < 0.01);

    let mut mesh = egui::Mesh::default();
    for &x in &columns {
        let Some((top, bottom)) = span_at(&outline, x) else {
            continue;
        };
        let t = (x - rect.left()) / rect.width();
        let shade = colour.gamma_multiply(fade_weight(t));
        let at = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x, top), shade);
        mesh.colored_vertex(pos2(x, bottom), shade);
        if at > 0 {
            mesh.add_triangle(at - 2, at - 1, at);
            mesh.add_triangle(at - 1, at + 1, at);
        }
    }
    egui::Shape::mesh(mesh)
}

/// Where the vertical line at `x` enters and leaves the convex `outline`.
fn span_at(outline: &[egui::Pos2], x: f32) -> Option<(f32, f32)> {
    let mut span: Option<(f32, f32)> = None;
    for (i, &from) in outline.iter().enumerate() {
        let to = outline[(i + 1) % outline.len()];
        let (low, high) = if from.x <= to.x {
            (from, to)
        } else {
            (to, from)
        };
        if x < low.x || x > high.x {
            continue;
        }
        let crossings = if (high.x - low.x).abs() < f32::EPSILON {
            [low.y, high.y]
        } else {
            let y = egui::lerp(low.y..=high.y, (x - low.x) / (high.x - low.x));
            [y, y]
        };
        for y in crossings {
            span = Some(span.map_or((y, y), |(top, bottom)| (top.min(y), bottom.max(y))));
        }
    }
    span
}

/// Ease the final fill's RGB. Untinted custom panels keep their alpha while
/// the colour returns to the panel colour.
fn eased_fill(ctx: &egui::Context, panel: Color32, tint: Option<Color32>) -> Color32 {
    let target = tint.map_or(panel, |tint| super::blend(panel, tint, TINT_STRENGTH));
    // Color32 stores premultiplied RGB, so interpolate unmultiplied channels.
    let [r, g, b, _] = target.to_srgba_unmultiplied();
    // A new pass after sign-out gets new ids without clearing other animations.
    let pass = ctx.cumulative_pass_nr();
    let session = ctx.data_mut(|data| {
        *data.get_temp_mut_or_insert_with(egui::Id::unique(TINT_SESSION_ID), || pass)
    });
    let channel = |axis: &'static str, value: u8| {
        ctx.animate_value_with_time(
            egui::Id::unique(("player-bar-tint", session, axis)),
            f32::from(value),
            crate::motion::seconds(ctx, TINT_FADE_SECONDS),
        )
        .round() as u8
    };
    let eased = [channel("r", r), channel("g", g), channel("b", b)];
    if eased == [r, g, b] {
        target
    } else {
        Color32::from_rgba_unmultiplied(eased[0], eased[1], eased[2], target.a())
    }
}

/// Draws the cover, title and save button; returns the right edge of what it
/// drew.
fn now_playing_block(
    app: &mut App,
    ui: &mut egui::Ui,
    region: Rect,
    now: Option<&NowPlaying>,
) -> f32 {
    let palette = app.palette;
    let cy = region.center().y;
    let cover_rect = Rect::from_min_size(pos2(region.left() + 4.0, cy - 28.0), Vec2::splat(56.0));

    let Some(now) = now else {
        super::widgets::paint_cover(ui, &palette, None, cover_rect, 6.0, Icon::Music, None);
        let text_left = cover_rect.right() + 12.0;
        let text_rect = Rect::from_min_size(
            pos2(text_left, cy - 17.0),
            vec2((region.right() - text_left - 8.0).max(40.0), 34.0),
        );
        let mut text_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(text_rect)
                .layout(Layout::top_down(Align::Min)),
        );
        text_ui.spacing_mut().item_spacing.y = 2.0;
        theme::text(
            &mut text_ui,
            gettext(app.locale, "Nothing playing"),
            theme::medium(14.0),
            palette.secondary,
        );
        theme::text(
            &mut text_ui,
            gettext(app.locale, "Pick a song, album, or playlist"),
            theme::regular(12.0),
            palette.secondary,
        );
        return text_ui.min_rect().right();
    };

    let start = cover_flight::next_shape(ui.ctx(), ui.layer_id());
    super::widgets::playing_cover(
        ui,
        &palette,
        app.backend.art(),
        "player-bar",
        app.small_art(now, cover_rect.width()),
        cover_rect,
        6.0,
    );
    cover_flight::painted(ui, cover_flight::Place::Bar, cover_rect, 6.0, start);
    let song = app.now_playing_item();
    let drag_sense = if song.is_some() {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let cover_response = ui
        .interact(
            cover_rect,
            egui::Id::unique("now-playing-cover"),
            drag_sense,
        )
        .on_hover_cursor(if song.is_some() {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::Default
        })
        .on_hover_text(gettext(app.locale, "Now playing"));
    cover_response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, gettext(app.locale, "Now playing"))
    });
    // Hovering the cover offers to dock the art large at the sidebar's
    // bottom, the way Spotify expands it. (#92)
    let art_available = now.art_url.is_some() || now.art_small.is_some();
    let expand_rect = Rect::from_center_size(
        pos2(cover_rect.right() - 10.0, cover_rect.top() + 10.0),
        Vec2::splat(18.0),
    );
    let offer_expand = art_available && !app.settings.art_expanded && app.settings.sidebar_visible;
    let over_expand = offer_expand && ui.rect_contains_pointer(expand_rect);
    if cover_response.clicked() && !over_expand {
        app.actions.push(Action::OpenNowPlayingPanel);
    }
    let expand_id = egui::Id::unique("now-playing-art-expand");
    // Focus keeps the button up once Tab has reached it.
    let expand_focused = ui.memory(|memory| memory.has_focus(expand_id));
    if offer_expand && (cover_response.hovered() || over_expand || expand_focused) {
        let label = gettext(app.locale, "Enlarge cover");
        let expand = ui
            .interact(expand_rect, expand_id, Sense::click())
            .on_hover_text(label.as_ref());
        expand.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label.as_ref())
        });
        ui.painter()
            .circle_filled(expand_rect.center(), 9.0, palette.panel.gamma_multiply(0.9));
        Icon::ChevronUp.image(palette.text, 12.0).paint_at(
            ui,
            Rect::from_center_size(expand_rect.center(), Vec2::splat(12.0)),
        );
        theme::focus_ring(ui, &expand);
        if expand.clicked() {
            app.settings.art_expanded = true;
            app.actions.push(Action::SettingsChanged);
        }
    }
    // The "DJ speaking" card stands in for a song the DJ has not played
    // yet: nothing to save.
    let saveable = !now.is_episode && now.uri != crate::dj::DJ_CONTEXT_URI;
    let dj_status = dj_status(app, now);
    let suggested = saveable && app.playing_suggestion(&now.uri);
    let heart_width = match (saveable, suggested) {
        (false, _) => 0.0,
        (true, false) => 42.0,
        (true, true) => 42.0 + 30.0,
    };
    let badge_width = if suggested { 14.0 + 6.0 } else { 0.0 };
    let text_left = cover_rect.right() + 12.0;
    let text_width = (region.right() - text_left - heart_width).max(40.0);
    let displayed_text_width: f32 = {
        let title =
            ui.painter()
                .layout_no_wrap(now.title.clone(), theme::medium(14.0), palette.text);
        let line = match &dj_status {
            Some(status) => format!("{} · {status}", now.subtitle),
            None => now.subtitle.clone(),
        };
        let subtitle = ui
            .painter()
            .layout_no_wrap(line, theme::regular(12.0), palette.secondary);
        title
            .size()
            .x
            .max(subtitle.size().x + badge_width)
            .min(text_width)
    };
    // The sung line takes a row under the song, which moves up to stay
    // centred with it.
    let row = if app.settings.lyrics_line_in_player_bar {
        LYRIC_ROW
    } else {
        0.0
    };
    let info_rect = Rect::from_min_size(
        pos2(text_left, cy - 18.0 - row / 2.0),
        vec2(text_width, 36.0),
    );
    if row > 0.0 {
        let line = Rect::from_min_size(
            pos2(text_left, info_rect.bottom()),
            vec2(region.right() - text_left, row),
        );
        sung_line(app, ui, now, line);
    }

    let mut text_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(info_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    text_ui.set_clip_rect(info_rect.intersect(ui.clip_rect()));
    text_ui.spacing_mut().item_spacing.y = 2.0;
    let arrival = super::lyrics::Arrival::begin(
        ui,
        ui.scope_id().with("bar-song-arrival"),
        &now.uri,
        app.motion.reduced(),
    );
    text_ui.multiply_opacity(arrival.shown());
    // A title with nowhere to go reads as plain text: only a real
    // destination earns the link's underline.
    let title_response = if now.album_id.is_some() || now.show_id.is_some() {
        theme::link(&mut text_ui, &now.title, theme::medium(14.0), palette.text)
    } else {
        theme::text(&mut text_ui, &now.title, theme::medium(14.0), palette.text)
    }
    .interact(drag_sense);
    if title_response.clicked() {
        if let Some(id) = &now.album_id {
            app.actions.push(Action::Open(Page::Album(id.clone())));
        } else if let Some(id) = &now.show_id {
            app.actions.push(Action::Open(Page::Show(id.clone())));
        }
    }
    let mut responses = vec![cover_response, title_response];
    text_ui.horizontal_top(|ui| {
        if suggested {
            ui.spacing_mut().item_spacing.x = 0.0;
            super::widgets::suggestion_badge(ui, &palette, app.locale, 14.0);
            ui.add_space(6.0);
        }
        if now.artists.is_empty() {
            // An episode: the line under the title is the show's name, a
            // link only when the show's page exists.
            let response = if now.show_id.is_some() {
                theme::link(ui, &now.subtitle, theme::regular(12.0), palette.secondary)
            } else {
                theme::text(ui, &now.subtitle, theme::regular(12.0), palette.secondary)
            }
            .interact(drag_sense);
            if response.clicked()
                && let Some(id) = &now.show_id
            {
                app.actions.push(Action::Open(Page::Show(id.clone())));
            }
            responses.push(response);
        } else {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (index, artist) in now.artists.iter().enumerate() {
                if index > 0 {
                    theme::text(ui, ", ", theme::regular(12.0), palette.secondary);
                }
                let response = if artist.id.is_some() {
                    theme::link(ui, &artist.name, theme::regular(12.0), palette.secondary)
                } else {
                    theme::text(ui, &artist.name, theme::regular(12.0), palette.secondary)
                }
                .interact(drag_sense);
                if response.clicked()
                    && let Some(id) = &artist.id
                {
                    app.actions.push(Action::Open(Page::Artist(id.clone())));
                }
                responses.push(response);
            }
        }
        if let Some(status) = &dj_status {
            ui.spacing_mut().item_spacing.x = 0.0;
            let lead = if now.artists.is_empty() && now.subtitle.is_empty() {
                ""
            } else {
                " · "
            };
            theme::text(
                ui,
                format!("{lead}{status}"),
                theme::regular(12.0),
                palette.secondary,
            );
        }
    });
    arrival.end(&text_ui);
    if responses
        .iter()
        .any(|response| response.drag_started_by(egui::PointerButton::Primary))
        && let Some(item) = &song
    {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            DragTrack {
                title: item.name().to_string(),
                image: app.item_image(item, 64).map(std::borrow::Cow::into_owned),
                items: vec![item.clone()],
                from: None,
                source_playlist: None,
                from_queue: false,
            },
        );
    }

    // The playing thing answers the same right-click menu as a table row,
    // from the cover or the words.
    if let Some(item) = &song {
        let context = app.editable_context_playlist();
        for response in &responses {
            super::held::Menu::new()
                .drawn_below(super::lyrics::SONG_SWAP_RISE)
                .show_context(response, |ui| {
                    super::widgets::item_menu(ui, app, item, context.as_ref(), None)
                });
        }
    }

    if !saveable {
        text_left + displayed_text_width
    } else if suggested {
        // The X, then the plus, as Spotify has them.
        let first = (text_left + displayed_text_width + 21.0).min(region.right() - 51.0);
        let cells = [0.0, 30.0]
            .map(|right| Rect::from_center_size(pos2(first + right, cy), Vec2::splat(30.0)));
        let id = egui::Id::unique("bar-suggestion");
        super::widgets::suggestion_buttons(ui, app, &palette, &now.uri, id, cells, 17.0);
        cells[1].right()
    } else {
        // Sit the button just past the actual text, not at the region's far
        // edge, so it stays visually attached to the title.
        let heart_x = (text_left + displayed_text_width + 21.0).min(region.right() - 21.0);
        let heart_rect = Rect::from_center_size(pos2(heart_x, cy), Vec2::splat(30.0));
        let mut heart_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(heart_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        save_button(
            app,
            &mut heart_ui,
            &palette,
            &now.uri,
            song.as_ref(),
            LIKED_POPUP_ID,
            17.0,
        );
        heart_rect.right()
    }
}

/// The height of the player bar's lyric line, with the gap over it.
const LYRIC_ROW: f32 = 17.0;

/// The line being sung, along `rect`: each comes up from under the one it
/// replaces as that fades away. Reduced motion swaps them.
fn sung_line(app: &App, ui: &egui::Ui, now: &NowPlaying, rect: Rect) {
    #[derive(Clone, Default)]
    struct Shown {
        uri: String,
        line: Option<String>,
        before: Option<String>,
        since: f64,
    }
    const TURN_S: f64 = 0.3;
    let (line, change) = super::lyrics::sung_line(app, now);
    let id = egui::Id::unique("player-bar-lyric-line");
    let time = ui.input(|input| input.time);
    let mut shown: Shown = ui.data(|data| data.get_temp(id)).unwrap_or_default();
    let words = shown.line.is_some() || shown.before.is_some();
    if shown.uri != now.uri || (words && app.dj().speaking) {
        // Another song, or the DJ's voice: the old words go at once.
        shown = Shown {
            uri: now.uri.clone(),
            line,
            before: None,
            since: time,
        };
        ui.data_mut(|data| data.insert_temp(id, shown.clone()));
    } else if shown.line != line {
        shown.before = std::mem::replace(&mut shown.line, line);
        shown.since = time;
        ui.data_mut(|data| data.insert_temp(id, shown.clone()));
    }
    let turned = if app.motion.reduced() {
        1.0
    } else {
        super::EASE_OUT.ease(((time - shown.since) / TURN_S) as f32)
    };
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let draw = |text: &Option<String>, opacity: f32, down: f32| {
        let Some(text) = text else { return };
        let colour = app.palette.text.gamma_multiply(0.85 * opacity);
        let galley =
            super::widgets::ellipsized(ui, text, theme::medium(12.0), colour, rect.width(), 1);
        painter.galley(rect.min + vec2(0.0, 1.0 + down), galley, colour);
    };
    if turned < 1.0 {
        draw(&shown.before, 1.0 - turned, -7.0 * turned);
        ui.ctx().request_repaint();
    }
    draw(&shown.line, turned, 7.0 * (1.0 - turned));
    if now.playing
        && let Some(change) = change
    {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(change));
    }
    if let Some(line) = &shown.line {
        ui.interact(rect, id, Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, line));
    }
}

/// What the bar says beside the artists in a DJ session: "DJ" over its
/// songs, and over the song it holds through a voice clip what that clip is
/// doing ("DJ speaking", "DJ paused" or "Changing DJ set…"). None for the
/// "DJ speaking" card, whose title already says so.
fn dj_status(app: &App, now: &NowPlaying) -> Option<String> {
    if !app.dj().session || now.uri == crate::dj::DJ_CONTEXT_URI {
        return None;
    }
    Some(
        app.dj_speech_status()
            .unwrap_or_else(|| gettext(app.locale, "DJ").into_owned()),
    )
}

/// The DJ button, which switches to the DJ's next set, drawn centred in
/// `cell`: a small "DJ" pill, green when a set change is ready, dimmed
/// with the reason in its tooltip when it isn't. Nothing outside a DJ
/// session.
pub(crate) fn dj_button(app: &mut App, ui: &mut egui::Ui, id: egui::Id, cell: Rect) {
    let Some((enabled, tooltip)) = app.dj_set_button() else {
        return;
    };
    let palette = app.palette;
    let label = gettext(app.locale, "DJ");
    let font = theme::bold(11.0);
    let text_width = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), palette.text)
        .size()
        .x;
    let pill = Rect::from_center_size(cell.center(), vec2((text_width + 12.0).max(26.0), 18.0));
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let mut response = ui.interact(pill, id, sense);
    if enabled {
        response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    let color = if !enabled {
        palette.dim
    } else if response.hovered() {
        palette.accent_hover
    } else {
        palette.accent
    };
    let painter = ui.painter();
    painter.rect_stroke(
        pill,
        egui::CornerRadius::same(9),
        egui::Stroke::new(1.5, color),
        egui::StrokeKind::Inside,
    );
    painter.text(
        pill.center(),
        egui::Align2::CENTER_CENTER,
        label.as_ref(),
        font,
        color,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &tooltip));
    theme::focus_ring(ui, &response);
    let clicked = response.clicked();
    response.on_hover_text(tooltip);
    if clicked {
        app.actions.push(Action::DjNextSet);
    }
}

/// Spotify's saved mark over `response`'s icon: a filled green disc with a
/// dark check, green whatever colour the cover lends the interface. It grows
/// the last of the way in as a song is saved, `shown` of 1, and back.
fn saved_mark(ui: &egui::Ui, response: &egui::Response, size: f32, shown: f32) {
    if ui.opacity() <= 0.0 || shown <= 0.0 {
        return;
    }
    let lit = motion::fade(ui, response.id.with("saved-mark"), response.hovered());
    let green = motion::mix(
        Color32::from_rgb(0x1e, 0xd7, 0x60),
        Color32::from_rgb(0x3b, 0xe4, 0x77),
        lit,
    );
    let size = size * egui::lerp(0.7..=1.0, shown);
    let center = response.rect.center();
    ui.painter()
        .circle_filled(center, size * 0.43, green.gamma_multiply(shown));
    theme::paint_icon(
        ui,
        Icon::Check,
        Rect::from_center_size(center, vec2(size * 0.55, size * 0.55)),
        size * 0.55,
        Color32::BLACK.gamma_multiply(shown),
    );
}

/// Spotify's plus: a song not yet saved shows a plus that likes it at once;
/// a song in Liked Songs or in one of the account's playlists shows a green
/// check that opens a checklist of Liked Songs and the playlists it can go
/// in. Only playlists whose rows were read or asked about count; `popup`
/// names the checklist, one per place, and `on` has the colours of the
/// surface the button sits on.
pub(crate) fn save_button(
    app: &mut App,
    ui: &mut egui::Ui,
    on: &theme::Palette,
    uri: &str,
    song: Option<&crate::api::models::PlayableItem>,
    popup: &str,
    size: f32,
) {
    let palette = app.palette;
    let saved = app.is_saved(uri).unwrap_or(false) || app.in_own_playlist(uri);
    // The green check stays green under the pointer, like shuffle.
    let (icon, color, hover, tooltip) = if saved {
        (
            Icon::CircleCheck,
            palette.accent,
            palette.accent_hover,
            gettext(app.locale, "Add to playlist"),
        )
    } else {
        (
            Icon::CirclePlus,
            on.secondary,
            on.text,
            gettext(app.locale, "Save to Liked Songs"),
        )
    };
    let reduced = app.motion.reduced();
    let key = egui::Id::unique(("save-button", popup));
    let response = animated(ui, key, reduced, Glyph::Plain, |ui| {
        let response = theme::icon_button(ui, icon, size, color, hover, &tooltip);
        let shown = motion::fade(ui, key.with("saved"), saved);
        saved_mark(ui, &response, size, shown);
        response
    });
    let popup_id = egui::Id::unique(popup);
    let query_id = popup_id.with("query");
    let checks_id = popup_id.with("checks");
    // What the menu holds while open, dropped once it closes.
    let forget = |ui: &mut egui::Ui| {
        ui.data_mut(|data| {
            data.remove::<String>(query_id);
            data.remove::<PlaylistChecks>(checks_id);
        });
    };
    // A liked song's heart opens a checklist of Liked Songs and the
    // playlists, as Spotify's phone app does: checks change nothing
    // until Done, and a click outside drops them. The first click on a
    // song not yet liked still likes it at once (#792).
    match song.filter(|_| saved) {
        None => {
            egui::Popup::close_id(ui.ctx(), popup_id);
            forget(ui);
            if response.clicked() {
                app.actions.push(Action::ToggleSaved(uri.to_string()));
            }
        }
        Some(item) => {
            let shown = fastframe_ui::Menu::new()
                .id(popup_id)
                .close_on_click_outside(true)
                .show(&response, |menu| {
                    let ui = menu.ui();
                    let stored = ui.data(|data| data.get_temp::<String>(query_id));
                    let fresh = stored.is_none();
                    let mut query = stored.unwrap_or_default();
                    let mut checks = ui
                        .data(|data| data.get_temp::<PlaylistChecks>(checks_id))
                        .filter(|checks| checks.uri == item.uri())
                        .unwrap_or_else(|| PlaylistChecks::new(app, item));
                    // Playlists whose rows are not loaded are asked about
                    // once, and ticked as their answers come in.
                    app.look_up_playlist_holds(&checks.unread(), item);
                    checks.refresh(app, item);
                    let before = app.actions.len();
                    let field = super::widgets::playlist_picker(
                        ui,
                        app,
                        std::slice::from_ref(item),
                        &mut query,
                        Some(&mut checks),
                    );
                    if fresh {
                        field.request_focus();
                    }
                    super::widgets::picker_separator(ui, &palette);
                    let done = ui
                        .with_layout(Layout::right_to_left(Align::Center), |ui| {
                            theme::pill_button(ui, &palette, &gettext(app.locale, "Done"), true)
                        })
                        .inner
                        .clicked();
                    if done {
                        // The box sets Liked Songs, whatever the lookup
                        // answered while the menu was open.
                        let liked_now = app.is_saved(uri) == Some(true);
                        if checks.liked_changed() && checks.liked != liked_now {
                            app.actions.push(if checks.liked {
                                Action::SetSavedMany {
                                    uris: vec![uri.to_string()],
                                    saved: true,
                                }
                            } else {
                                Action::ToggleSaved(uri.to_string())
                            });
                        }
                        let changes = checks.changes(app, item);
                        app.actions.extend(changes);
                    }
                    ui.data_mut(|data| {
                        data.insert_temp(query_id, query);
                        data.insert_temp(checks_id, checks);
                    });
                    // Done or New playlist closes it.
                    if done || app.actions.len() > before {
                        menu.close();
                    }
                });
            if shown.is_none() {
                forget(ui);
            }
        }
    }
}

/// The transport's button widths: icon buttons occupy icon size + 12; the
/// disc is 36.
const TRANSPORT_WIDTHS: [f32; 5] = [29.0, 30.0, 36.0, 30.0, 29.0];
const TRANSPORT_GAP: f32 = 10.0;

/// The transport's buttons from Shuffle to Repeat, centred in the bar.
fn transport_width() -> f32 {
    TRANSPORT_WIDTHS.iter().sum::<f32>() + TRANSPORT_GAP * 4.0
}

/// The id of the transport's `name` button, drawn in its cell without the
/// child Ui it once had: the id the child took from `ui` stays taken, so
/// the bar's later widgets keep theirs.
fn transport_id(ui: &mut egui::Ui, name: &'static str) -> egui::Id {
    ui.skip_ahead_auto_ids(1);
    ui.scope_id().with(("transport", name))
}

/// What the shuffle button is called in its current mode.
pub(super) fn shuffle_label(app: &App, smart: bool) -> std::borrow::Cow<'static, str> {
    if smart {
        gettext(app.locale, "Smart Shuffle")
    } else {
        gettext(app.locale, "Shuffle")
    }
}

/// How a repeat button shows its mode.
pub(super) struct RepeatLook {
    pub on: bool,
    /// The mode it is in, for assistive technology. With `on` it says both
    /// what repeats and whether anything does.
    pub name: std::borrow::Cow<'static, str>,
    /// What a press does next, for the tooltip.
    pub tip: std::borrow::Cow<'static, str>,
}

pub(super) fn repeat_look(app: &App, repeat: RepeatMode) -> RepeatLook {
    let locale = app.locale;
    let (on, name, tip) = match repeat {
        RepeatMode::Off => (false, gettext(locale, "Repeat"), gettext(locale, "Repeat")),
        RepeatMode::Context => (
            true,
            gettext(locale, "Repeat"),
            gettext(locale, "Repeat one"),
        ),
        RepeatMode::Track => (
            true,
            gettext(locale, "Repeat one"),
            gettext(locale, "Repeat off"),
        ),
    };
    RepeatLook { on, name, tip }
}

/// Shuffle's glyph at `size`, and the size to draw it at. Smart Shuffle's is
/// one drawing with a star for the first strand, larger so its arrows keep
/// their weight.
fn shuffle_glyph(smart: bool, size: f32) -> (Icon, f32) {
    if smart {
        (Icon::ShuffleSmart, (size * 1.2).round())
    } else {
        (Icon::Shuffle, size)
    }
}

/// Shuffle's glyph at `size` on its way to Smart Shuffle's, or back.
pub(super) fn shuffle_turn(ui: &egui::Ui, id: egui::Id, smart: bool, size: f32) -> Turn {
    Turn::new(
        ui,
        id,
        smart,
        shuffle_glyph(false, size),
        shuffle_glyph(true, size),
    )
}

/// Repeat's glyph at `size` on its way to the one that repeats one song, or
/// back.
pub(super) fn repeat_turn(ui: &egui::Ui, id: egui::Id, repeat: RepeatMode, size: f32) -> Turn {
    let one = repeat == RepeatMode::Track;
    Turn::new(ui, id, one, (Icon::Repeat, size), (Icon::Repeat1, size))
}

/// The dot under a shuffle or repeat that is on, as Spotify's bar has it.
fn on_dot(ui: &egui::Ui, cell: Rect, color: Color32) {
    ui.painter()
        .circle_filled(cell.center() + vec2(0.0, 15.0), 2.0, color);
}

/// How far the toggle `id` has turned on, with its colours on the way: `off`
/// to the accent, and the same under the pointer.
fn toggle_look(
    ui: &egui::Ui,
    id: egui::Id,
    on: bool,
    palette: &theme::Palette,
    off: Color32,
) -> (f32, Color32, Color32) {
    let on = motion::fade(ui, id.with("on"), on);
    (
        on,
        motion::mix(off, palette.accent, on),
        motion::mix(palette.text, palette.accent_hover, on),
    )
}

/// Whether the transport draws its loading spinner in place of play/pause.
/// It spins from a press of Play or a song pick until Spotify reacts. A play
/// held for a connecting engine keeps the pause control instead: the wait may
/// be long, and Pause is what cancels it (#1324).
pub(crate) fn transport_shows_spinner(app: &App, now: Option<&NowPlaying>) -> bool {
    let playing = now.is_some_and(|now| now.playing);
    let loading = now.is_some_and(|now| now.loading);
    (loading || app.any_play_pending()) && !(playing && app.play_held())
}

fn transport(app: &mut App, ui: &mut egui::Ui, now: Option<&NowPlaying>, region: Rect) {
    let palette = app.palette;
    // Everything here is placed with explicit rects: egui's implicit rows
    // centre each widget in the row height known when it is added, which
    // left earlier icons riding high next to the play disc.
    //
    // The buttons row (36) and the progress row (~15, after a 6px gap) form
    // one cluster, centred as a group in the 88px bar: the buttons sit 8px
    // above the bar's midline and the progress row 23px below it. Measured
    // on screen this puts equal breathing room above and beneath the
    // cluster.
    let cy = region.center().y - 8.0;
    let enabled = now.is_some_and(|now| now.can_control) || app.is_connected();
    let playing = now.is_some_and(|now| now.playing);
    let shuffle = now.map_or_else(|| app.playing_context_shuffle(), |now| now.shuffle);
    let repeat = now.map(|now| now.repeat).unwrap_or_default();
    let dim = if enabled {
        palette.secondary
    } else {
        palette.dim
    };

    let widths = TRANSPORT_WIDTHS;
    let mut x = region.center().x - transport_width() / 2.0;
    let mut slot = |width: f32| {
        let rect = Rect::from_center_size(pos2(x + width / 2.0, cy), vec2(width, 36.0));
        x += width + TRANSPORT_GAP;
        rect
    };
    let centered = |ui: &mut egui::Ui, rect: Rect| {
        ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        )
    };
    let hidden = ui.opacity() == 0.0;

    let id = transport_id(ui, "shuffle");
    // The DJ always plays in order, so its session puts the DJ button,
    // which changes sets, where shuffle was, as Spotify's own bar does.
    let shuffle_cell = slot(widths[0]);
    if app.dj_set_button().is_some() {
        if !hidden {
            dj_button(app, ui, id, shuffle_cell);
        }
    } else {
        let (shuffled, shuffle_color, shuffle_hover) = toggle_look(ui, id, shuffle, &palette, dim);
        let smart = shuffle && app.smart_shuffle();
        let shuffle_label = shuffle_label(app, smart);
        let glyph = shuffle_turn(ui, id, smart, 17.0);
        let shuffle_button = animated(
            ui,
            egui::Id::unique("bar-shuffle"),
            app.motion.reduced(),
            Glyph::Plain,
            |ui| {
                let button = theme::icon_button_in_cell(
                    ui,
                    id,
                    shuffle_cell,
                    glyph.icon(),
                    glyph.size(),
                    glyph.leaving(shuffle_color),
                    glyph.leaving(shuffle_hover),
                    hidden,
                    &shuffle_label,
                );
                if !hidden {
                    glyph.paint(ui, &button, [shuffle_color, shuffle_hover]);
                }
                if shuffled > 0.0 && !hidden {
                    on_dot(ui, shuffle_cell, palette.accent.gamma_multiply(shuffled));
                }
                button
            },
        );
        shuffle_button.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::CheckBox,
                ui.is_enabled(),
                shuffle,
                shuffle_label.as_ref(),
            )
        });
        if shuffle_button.clicked() {
            app.actions.push(Action::CycleShuffle);
        }
    }

    let reduced = app.motion.reduced();
    let id = transport_id(ui, "previous");
    let cell = slot(widths[1]);
    if animated(
        ui,
        egui::Id::unique("bar-previous"),
        reduced,
        Glyph::Skip { forward: false },
        |ui| {
            theme::icon_button_in_cell(
                ui,
                id,
                cell,
                Icon::SkipBackFilled,
                18.0,
                dim,
                palette.text,
                hidden,
                &gettext(app.locale, "Previous"),
            )
        },
    )
    .clicked()
    {
        app.actions.push(Action::Previous);
    }

    let disc = slot(widths[2]);
    if transport_shows_spinner(app, now) {
        let mut cell = centered(ui, disc);
        theme::circle_spinner(
            &mut cell,
            36.0,
            palette.text,
            palette.window,
            &gettext(app.locale, "Loading…"),
        );
    } else {
        let icon = if playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        let hover = palette.text_hover();
        let id = transport_id(ui, "play");
        if animated(
            ui,
            egui::Id::unique("bar-play"),
            reduced,
            Glyph::PlayPause { playing },
            |ui| {
                theme::circle_button_in_cell(
                    ui,
                    id,
                    disc,
                    icon,
                    36.0,
                    palette.text,
                    hover,
                    palette.window,
                    &if playing {
                        gettext(app.locale, "Pause")
                    } else {
                        gettext(app.locale, "Play")
                    },
                )
            },
        )
        .clicked()
        {
            app.actions.push(Action::TogglePlay);
        }
    }

    let id = transport_id(ui, "next");
    let cell = slot(widths[3]);
    if animated(
        ui,
        egui::Id::unique("bar-next"),
        reduced,
        Glyph::Skip { forward: true },
        |ui| {
            theme::icon_button_in_cell(
                ui,
                id,
                cell,
                Icon::SkipForwardFilled,
                18.0,
                dim,
                palette.text,
                hidden,
                &gettext(app.locale, "Next"),
            )
        },
    )
    .clicked()
    {
        app.actions.push(Action::Next);
    }

    let mode = repeat;
    let repeat = repeat_look(app, mode);
    let id = transport_id(ui, "repeat");
    let glyph = repeat_turn(ui, id, mode, 17.0);
    let (repeating, repeat_color, repeat_hover) = toggle_look(ui, id, repeat.on, &palette, dim);
    let cell = slot(widths[4]);
    let response = animated(
        ui,
        egui::Id::unique("bar-repeat"),
        reduced,
        Glyph::Plain,
        |ui| {
            if repeating > 0.0 && !hidden {
                on_dot(ui, cell, palette.accent.gamma_multiply(repeating));
            }
            let button = theme::icon_button_in_cell(
                ui,
                id,
                cell,
                glyph.icon(),
                glyph.size(),
                glyph.leaving(repeat_color),
                glyph.leaving(repeat_hover),
                hidden,
                &repeat.tip,
            );
            if !hidden {
                glyph.paint(ui, &button, [repeat_color, repeat_hover]);
            }
            button
        },
    );
    theme::report_toggle(ui, &response, repeat.on, &repeat.name);
    if response.clicked() {
        app.actions.push(Action::CycleRepeat);
    }

    // Progress row, just below the buttons (disc bottom + 6px gap + half of
    // the time text's line height).
    let row_cy = cy + 31.0;
    let slider_width = (region.width() - 120.0).clamp(120.0, 620.0);
    let (position, duration) = now
        .map(|now| (now.position_ms, now.duration_ms))
        .unwrap_or((0, 0));
    let shown_position = match app.seek_preview {
        Some(fraction) => (fraction * duration as f32) as u32,
        None => position,
    };
    let time_color = if now.is_some() {
        palette.secondary
    } else {
        palette.dim
    };
    let slider_left = region.center().x - slider_width / 2.0;
    ui.painter().text(
        pos2(slider_left - 8.0, row_cy),
        egui::Align2::RIGHT_CENTER,
        util::format_duration_ms(shown_position),
        theme::regular(11.5),
        time_color,
    );
    let slider_rect =
        Rect::from_center_size(pos2(region.center().x, row_cy), vec2(slider_width, 24.0));
    // The slider fills its rectangle, as it did in a child Ui of its own;
    // the id that child took stays taken, so the bar's later ids keep.
    ui.skip_ahead_auto_ids(1);
    let fraction = if duration > 0 {
        position as f32 / duration as f32
    } else {
        0.0
    };
    match thin_slider_at(
        ui,
        &palette,
        egui::Id::unique("seek-slider"),
        &gettext(app.locale, "Playback position (%)"),
        fraction,
        slider_rect.round_ui(),
        None,
    ) {
        SliderEvent::Dragging(value) => {
            if crate::trackpad::seek_end_reached(app.seek_preview.unwrap_or(fraction), value) {
                app.actions.push(Action::HapticTick);
            }
            app.seek_preview = Some(value);
        }
        SliderEvent::Committed(value) => {
            app.seek_preview = None;
            if duration > 0 {
                app.actions
                    .push(Action::Seek((value * duration as f32) as u32));
            }
        }
        SliderEvent::None => {}
    }
    // A time bubble at the pointer while the bar is hovered or dragged, as
    // Spotify's own player bar shows.
    let held = app.seek_preview.is_some();
    if (held || ui.rect_contains_pointer(slider_rect.expand(4.0))) && duration > 0 {
        let pointer = ui.ctx().pointer_latest_pos();
        let hover = pointer.map_or(fraction, |p| {
            ((p.x - slider_rect.left()) / slider_rect.width().max(1.0)).clamp(0.0, 1.0)
        });
        let value = if held {
            app.seek_preview.unwrap_or(fraction)
        } else {
            hover
        };
        let text = util::format_duration_ms((value * duration as f32) as u32);
        let painter = ui.painter();
        let galley = painter.layout_no_wrap(text, theme::regular(11.5), palette.text);
        let size = galley.size() + vec2(10.0, 5.0);
        let x = (slider_rect.left() + slider_rect.width() * hover).clamp(
            slider_rect.left() + size.x / 2.0,
            slider_rect.right() - size.x / 2.0,
        );
        let bubble = Rect::from_center_size(pos2(x, slider_rect.top() - 7.0 - size.y / 2.0), size);
        painter.rect_filled(bubble, 3.0, palette.surface_hover);
        painter.galley(
            pos2(
                bubble.center().x - galley.size().x / 2.0,
                bubble.center().y - galley.size().y / 2.0,
            ),
            galley,
            palette.text,
        );
    }
    ui.painter().text(
        pos2(slider_left + slider_width + 8.0, row_cy),
        egui::Align2::LEFT_CENTER,
        util::format_duration_ms(duration),
        theme::regular(11.5),
        time_color,
    );
}

/// What the right of the bar always holds, in points: the volume slider and
/// its button, the devices, queue and lyrics buttons, and the gaps.
const EXTRAS_WIDTH: f32 = 92.0 + 4.0 * (18.0 + theme::ICON_BUTTON_PAD) + 4.0 * 6.0 + 4.0;

/// How long the volume slider is with `room` points right of the transport:
/// it shortens, then goes, before the bar's buttons run into each other. The
/// mute button and the volume keys stay.
fn volume_slider_width(room: f32) -> Option<f32> {
    const FULL: f32 = 92.0;
    const LEAST: f32 = 40.0;
    let width = (room - TRANSPORT_GAP - (EXTRAS_WIDTH - FULL)).min(FULL);
    (width >= LEAST).then_some(width)
}

/// Whether the full screen button has room beside the rest, keeping clear of
/// the transport, with `room` points to the right of it.
fn full_screen_button_fits(room: f32) -> bool {
    room - EXTRAS_WIDTH - TRANSPORT_GAP >= 18.0 + theme::ICON_BUTTON_PAD + 6.0
}

/// The controls at the bar's right end.
fn extras(app: &mut App, ui: &mut egui::Ui, now: Option<&NowPlaying>, transport_right: f32) {
    let palette = app.palette;
    ui.spacing_mut().item_spacing.x = 6.0;
    let volume = now
        .map(|now| now.volume_percent)
        .unwrap_or_else(|| crate::app::volume_to_percent(app.local.volume));
    let shown = match app.volume_preview {
        Some(fraction) => (fraction * 100.0).round() as u8,
        None => volume,
    };
    // Some remote devices, such as a phone playing over Bluetooth, refuse
    // volume changes from other apps: show their volume but don't offer to
    // change it.
    let adjustable = !app.soloist_waiting() && now.is_none_or(|now| now.can_set_volume);
    // The bar's last controls, right of the volume, like Spotify's. They give
    // way before anything else; their shortcuts stay.
    let room = ui.max_rect().right() - transport_right;
    if full_screen_button_fits(room) {
        let inside = app.lyrics_fullscreen.is_some();
        let (icon, tip) = if inside {
            (Icon::Shrink, gettext(app.locale, "Leave full screen (Esc)"))
        } else {
            (Icon::Expand, gettext(app.locale, "Full screen lyrics"))
        };
        if theme::icon_button(ui, icon, 18.0, palette.secondary, palette.text, &tip).clicked() {
            app.actions.push(Action::SetLyricsFullscreen(!inside));
        }
    }
    let controls = ui.add_enabled_ui(adjustable, |ui| {
        let id = egui::Id::unique("volume-slider");
        let slider = match volume_slider_width(room) {
            Some(width) => thin_slider(
                ui,
                &palette,
                id,
                &gettext(app.locale, "Volume (%)"),
                shown as f32 / 100.0,
                width,
                Some(0.05),
            ),
            // A drag under way when the slider goes ends where it was:
            // nothing is left to hear the button come up.
            None => ui
                .data_mut(|data| data.remove_temp::<f32>(id))
                .map_or(SliderEvent::None, SliderEvent::Committed),
        };
        if let SliderEvent::Dragging(value) | SliderEvent::Committed(value) = slider
            && crate::trackpad::volume_limit_reached(shown, (value * 100.0).round() as u8)
        {
            app.actions.push(Action::HapticTick);
        }
        match slider {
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
        let volume_icon = match shown {
            0 => Icon::VolumeX,
            1..=33 => Icon::Volume,
            34..=66 => Icon::Volume1,
            _ => Icon::Volume2,
        };
        if theme::icon_button(
            ui,
            volume_icon,
            18.0,
            palette.secondary,
            palette.text,
            &if shown == 0 {
                gettext(app.locale, "Unmute")
            } else {
                gettext(app.locale, "Mute")
            },
        )
        .clicked()
        {
            app.actions.push(Action::ToggleMute);
        }
    });
    if !adjustable {
        ui.interact(
            controls.response.rect,
            egui::Id::unique("volume-fixed"),
            egui::Sense::hover(),
        )
        .on_hover_text(gettext(
            app.locale,
            "This device's volume can't be changed from RustiSpot",
        ));
    }
    ui.add_space(4.0);
    let remote = now.is_some_and(|now| !now.local) && !app.targets_own_soloist();
    // Playing elsewhere, the button shows that device's own icon.
    let icon = now
        .filter(|_| remote)
        .and_then(|now| now.device_kind.as_deref())
        .map_or(Icon::Speaker, super::devices::device_icon);
    let devices = theme::icon_button(
        ui,
        icon,
        18.0,
        if remote {
            palette.accent
        } else {
            palette.secondary
        },
        palette.text,
        &gettext(app.locale, "Connect to a device"),
    );
    ui.ctx().data_mut(|data| {
        data.insert_temp(
            egui::Id::unique(super::devices::BUTTON_RECT_ID),
            devices.rect,
        )
    });
    if devices.clicked() {
        app.actions.push(Action::ToggleDevicesPopup);
    }
    let queue_open = app.show_queue_panel || matches!(app.page(), Page::Queue);
    let queue_button = theme::icon_button(
        ui,
        Icon::ListVideo,
        18.0,
        if queue_open {
            palette.accent
        } else {
            palette.secondary
        },
        palette.text,
        &gettext(app.locale, "Queue"),
    );
    theme::report_toggle(ui, &queue_button, queue_open, &gettext(app.locale, "Queue"));
    if queue_button.clicked() {
        app.actions.push(Action::ToggleQueuePanel);
    }
    // A dragged song dropped on the queue button queues it, same as the
    // "Add to queue" menu item.
    if let Some(track) = queue_button.dnd_release_payload::<DragTrack>() {
        app.actions.push(Action::QueueMany {
            songs: track
                .items
                .iter()
                .map(|item| (item.uri().to_string(), item.name().to_string()))
                .collect(),
        });
    }
    let lyrics_button = theme::icon_button(
        ui,
        Icon::Mic,
        18.0,
        if app.show_lyrics_panel {
            palette.accent
        } else {
            palette.secondary
        },
        palette.text,
        &gettext(app.locale, "Lyrics"),
    );
    theme::report_toggle(
        ui,
        &lyrics_button,
        app.show_lyrics_panel,
        &gettext(app.locale, "Lyrics"),
    );
    if lyrics_button.clicked() {
        app.actions.push(Action::ToggleLyricsPanel);
    }
    stream_badge(app, ui, now, transport_right);
}

fn stream_badge(app: &App, ui: &mut egui::Ui, now: Option<&NowPlaying>, transport_right: f32) {
    let Some(stream) = now.and_then(|now| app.soloist_stream(&now.uri)) else {
        return;
    };
    let palette = app.palette;
    let full = if stream.lossless() {
        palette.accent
    } else {
        palette.secondary
    };
    // Quiet until asked: faint small text, with its outline and full colour
    // only under the pointer, so it does not compete with the controls.
    let font = theme::medium(11.0);
    let galley = ui.painter().layout_no_wrap(stream.label(), font, full);
    let padding = vec2(6.0, 2.0);
    let size = galley.size() + padding * 2.0;
    let left = ui.min_rect().left() - ui.spacing().item_spacing.x - size.x;
    if left - transport_right < TRANSPORT_GAP {
        return;
    }
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let lit = ui.ctx().animate_bool_with_time(
        egui::Id::unique("player-bar-stream-badge"),
        response.hovered(),
        0.15,
    );
    let colour = full.gamma_multiply(0.45 + 0.55 * lit);
    let painter = ui.painter();
    if lit > 0.0 {
        painter.rect_stroke(
            rect,
            4.0,
            egui::Stroke::new(1.0, full.gamma_multiply(lit)),
            egui::StrokeKind::Inside,
        );
    }
    painter.galley_with_override_text_color(rect.min + padding, galley, colour);
    response.on_hover_text(stream_detail(
        app.locale,
        stream,
        app.settings.soloist_normalize,
    ));
}

fn stream_detail(
    locale: crate::i18n::Locale,
    stream: &crate::soloist::quality::Stream,
    normalize: bool,
) -> String {
    let mut lines = vec![format!(
        "{}: {}",
        gettext(locale, "Format"),
        if stream.lossless() {
            format!("{} ({})", stream.codec_name(), gettext(locale, "lossless"))
        } else {
            stream.codec_name()
        }
    )];
    if let Some(bits) = stream.bit_depth() {
        lines.push(format!("{}: {bits}-bit", gettext(locale, "Bit depth")));
    }
    lines.push(format!(
        "{}: {} kHz",
        gettext(locale, "Sample rate"),
        stream.khz()
    ));
    if stream.average_bitrate > 0 {
        lines.push(format!(
            "{}: {} kbps",
            gettext(locale, "Bitrate"),
            stream.kbps()
        ));
    }
    if stream.bitrate > 0 {
        lines.push(format!(
            "{}: {} kbps",
            gettext(locale, "Quality tier"),
            stream.bitrate / 1000
        ));
    }
    if !stream.sample_format.is_empty() {
        lines.push(format!(
            "{}: {}",
            gettext(locale, "Decoded as"),
            stream.sample_format
        ));
    }
    if !stream.output.is_empty() {
        lines.push(format!("{}: {}", gettext(locale, "Output"), stream.output));
    }
    let normalization = match stream.gain_db {
        _ if !normalize => gettext(locale, "Off").into_owned(),
        Some(gain) => format!("{} ({gain:+.1} dB)", stream.normalization),
        None if stream.normalization.is_empty() => gettext(locale, "On").into_owned(),
        None => stream.normalization.clone(),
    };
    lines.push(format!(
        "{}: {normalization}",
        gettext(locale, "Normalization")
    ));
    lines.join("\n")
}

#[cfg(test)]
mod player_bar_tint_tests {
    use super::*;
    use crate::theme::Palette;

    /// Run one frame at `time` and report the bar's actual fill.
    fn frame(ctx: &egui::Context, time: f64, panel: Color32, tint: Option<Color32>) -> Color32 {
        let mut fill = Color32::PLACEHOLDER;
        let mut output = ctx.run_ui(
            egui::RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ui| fill = eased_fill(ui.ctx(), panel, tint),
        );
        output.textures_delta.clear();
        fill
    }

    /// The minimum window and, under a tiling window manager, less than it.
    #[test]
    fn the_volume_slider_gives_way_before_the_buttons_touch() {
        let room = |window: f32| (window - 32.0) / 2.0 - transport_width() / 2.0;
        assert_eq!(volume_slider_width(room(1200.0)), Some(92.0));
        assert_eq!(volume_slider_width(room(760.0)), Some(92.0));
        for window in [560.0, 600.0, 660.0, 700.0] {
            let slider = volume_slider_width(room(window));
            let used = EXTRAS_WIDTH - 92.0 + slider.unwrap_or(0.0);
            assert!(
                used + TRANSPORT_GAP <= room(window) + 0.01,
                "{window}: {slider:?}"
            );
        }
        assert_eq!(volume_slider_width(room(560.0)), None);
    }

    #[test]
    fn a_song_without_art_preserves_translucent_panel() {
        for panel in [
            Palette::dark().panel,
            Palette::light().panel,
            Color32::from_rgba_unmultiplied(80, 120, 180, 128),
        ] {
            let ctx = egui::Context::default();
            assert_eq!(frame(&ctx, 0.0, panel, None), panel);
            let art = Color32::from_rgb(200, 40, 90);
            frame(&ctx, 0.1, panel, Some(art));
            frame(&ctx, 0.6, panel, Some(art));
            assert_eq!(frame(&ctx, 0.7, panel, None).a(), panel.a());
            assert_eq!(frame(&ctx, 1.2, panel, None), panel);
        }
    }

    #[test]
    fn the_first_frame_shows_the_tint_without_fading_in() {
        let ctx = egui::Context::default();
        let panel = Palette::dark().panel;
        let art = Color32::from_rgb(200, 40, 90);
        assert_eq!(
            frame(&ctx, 0.0, panel, Some(art)),
            super::super::blend(panel, art, TINT_STRENGTH)
        );
    }

    #[test]
    fn first_art_after_an_untinted_frame_fades_in() {
        let ctx = egui::Context::default();
        let panel = Palette::dark().panel;
        let art = Color32::from_rgb(220, 140, 160);
        let target = super::super::blend(panel, art, TINT_STRENGTH);
        let fade = f64::from(TINT_FADE_SECONDS);

        assert_eq!(frame(&ctx, 0.0, panel, None), panel);
        assert_eq!(frame(&ctx, 0.1, panel, Some(art)), panel);
        let middle = frame(&ctx, 0.1 + fade / 2.0, panel, Some(art));
        assert_ne!(middle, panel);
        assert_ne!(middle, target);
        assert_eq!(frame(&ctx, 0.1 + fade, panel, Some(art)), target);
    }

    #[test]
    fn changing_songs_mid_fade_continues_from_the_visible_colour() {
        let ctx = egui::Context::default();
        let panel = Palette::dark().panel;
        let first = Color32::from_rgb(20, 40, 60);
        let second = Color32::from_rgb(220, 140, 160);
        let third = Color32::from_rgb(40, 230, 30);
        let first_fill = super::super::blend(panel, first, TINT_STRENGTH);
        let second_fill = super::super::blend(panel, second, TINT_STRENGTH);
        let third_fill = super::super::blend(panel, third, TINT_STRENGTH);
        let fade = f64::from(TINT_FADE_SECONDS);

        assert_eq!(frame(&ctx, 0.0, panel, Some(first)), first_fill);
        assert_eq!(frame(&ctx, 0.05, panel, Some(second)), first_fill);
        let middle = frame(&ctx, 0.2, panel, Some(second));
        assert_ne!(middle, first_fill);
        assert_ne!(middle, second_fill);
        assert_eq!(frame(&ctx, 0.2, panel, Some(third)), middle);
        assert_ne!(frame(&ctx, 0.2 + fade / 2.0, panel, Some(third)), middle);
        assert_eq!(frame(&ctx, 0.2 + fade, panel, Some(third)), third_fill);
    }

    #[test]
    fn a_new_session_does_not_reuse_the_previous_tint() {
        let ctx = egui::Context::default();
        let panel = Palette::dark().panel;
        let first = Color32::from_rgb(20, 40, 60);
        let second = Color32::from_rgb(220, 140, 160);
        let next_session = Color32::from_rgb(40, 230, 30);

        frame(&ctx, 0.0, panel, Some(first));
        frame(&ctx, 0.1, panel, Some(second));
        assert_ne!(
            frame(&ctx, 0.2, panel, Some(second)),
            super::super::blend(panel, second, TINT_STRENGTH)
        );

        end_tint_session(&ctx);
        assert_eq!(
            frame(&ctx, 0.21, panel, Some(next_session)),
            super::super::blend(panel, next_session, TINT_STRENGTH)
        );

        end_tint_session(&ctx);
        assert_eq!(frame(&ctx, 0.22, panel, None), panel);
    }

    /// A window too narrow for them loses the buttons, not the volume.
    #[test]
    fn the_full_screen_button_goes_when_the_bar_is_tight() {
        assert!(full_screen_button_fits(300.0));
        assert!(!full_screen_button_fits(200.0));
    }
}

#[cfg(test)]
mod cover_ambience_fade_tests {
    use super::{fade_weight, span_at};
    use egui::{Rect, pos2};

    #[test]
    fn the_card_follows_the_cards_corners() {
        let card = Rect::from_min_max(pos2(8.0, 0.0), pos2(208.0, 72.0));
        let outline = crate::ui::shape::outline(card, crate::ui::CARD_RADIUS);
        let (top, bottom) = span_at(&outline, 108.0).expect("the middle is inside");
        assert!(top.abs() < 0.01 && (bottom - 72.0).abs() < 0.01);
        let (top, bottom) = span_at(&outline, 9.0).expect("the edge is inside");
        assert!(
            top > 0.5 && bottom < 71.5,
            "the corner must pull in: {top}..{bottom}"
        );
        assert_eq!(span_at(&outline, 7.0), None);
    }

    #[test]
    fn the_fade_holds_behind_the_cover_and_ends_with_no_step() {
        assert_eq!(fade_weight(0.0), 1.0);
        assert_eq!(fade_weight(0.1), 1.0);
        assert_eq!(fade_weight(1.0), 0.0);
        // A flat tail: the last tenth carries almost nothing, so the card's
        // right edge cannot show.
        assert!(fade_weight(0.9) < 0.04, "{}", fade_weight(0.9));
        let mut last = 1.0;
        for step in 0..=100 {
            let weight = fade_weight(step as f32 / 100.0);
            assert!(weight <= last);
            last = weight;
        }
    }
}
