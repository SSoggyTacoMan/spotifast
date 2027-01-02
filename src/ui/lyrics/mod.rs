//! The words of the playing track: Spicy Lyrics Mobile's renderer, in the
//! Now Playing panel's card, the Lyrics view and full screen.

use egui::{Align, Color32, Frame, Layout, Margin, Rect, Sense, UiBuilder, pos2, vec2};

use std::sync::Arc;

use crate::app::App;
use crate::i18n::gettext;
use crate::lyrics::Lyrics;
use crate::model::{Action, Loadable};
use crate::settings::{NowPlayingAlbum, ViewControlsPosition};
use crate::theme::{self, Icon};

use super::widgets;

mod animator;
mod backdrop;
mod bloom;
mod canvas_cover;
mod clock;
mod cover_change;
mod frame;
mod glass;
pub(crate) mod glide;
mod glyph;
mod gpu;
#[cfg(any(debug_assertions, feature = "demo"))]
mod hud;
mod layout;
pub(crate) mod motion;
mod refined;
mod scroll;
mod settings_window;
mod stage;
mod timeline;
pub(crate) mod transport;

pub(crate) use cover_change::CoverDirection;
pub(crate) use glass::held_frost;
/// Shows the lyrics frame-time readout in a demo build, for performance work.
#[cfg(feature = "demo")]
pub fn enable_frame_hud() {
    hud::enable();
}

#[cfg(test)]
pub use stage::drawn;
#[cfg(all(test, feature = "demo"))]
pub use stage::drawn_dots;

/// Draws the lyrics settings window while it is open.
pub fn settings_window(app: &mut App, ctx: &egui::Context) {
    settings_window::show(app, ctx);
}

/// Opens the lyrics settings window, as its gear does.
#[cfg(test)]
pub fn open_settings_window(ctx: &egui::Context) {
    settings_window::open(ctx);
}

/// How far one step moves a song's own lyrics timing.
pub(crate) const TIMING_STEP_MS: i32 = settings_window::TRACK_OFFSET_STEP_MS;

/// A song's own lyrics timing as text, such as `+0.3 s`.
pub(crate) fn timing_label(ms: i32) -> String {
    settings_window::offset_label(ms)
}

/// Opens the lyrics settings window on `category` in this context.
#[cfg(test)]
pub fn open_settings_window_on(ctx: &egui::Context, category: &str) {
    settings_window::open_on(ctx, category);
}

/// Opens the lyrics settings window on `category` at the next frame.
#[cfg(feature = "demo")]
pub fn demo_open_settings(category: &str) {
    settings_window::demo_open(category);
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
    Episode,
    /// Spotify DJ is speaking: its voice clips have no lyrics.
    Dj,
}

fn shown_lyrics(app: &App) -> Result<Arc<Lyrics>, Missing> {
    // Before anything else: while the DJ speaks the player holds the last
    // song, whose lyrics are still loaded, and they must not show over the
    // voice (ROADMAP 8.4). A DJ-set song shows its lyrics as any song does.
    if app.dj().speaking {
        return Err(Missing::Dj);
    }
    // The frame cache first: the common case, without cloning NowPlaying.
    let mut slot = None;
    let now = app.frame_now_or_owned(&mut slot);
    if now.is_none() && app.now_playing().is_none() {
        return Err(Missing::Nothing);
    }
    // Podcast episodes never have lyrics; say so instead of "not found".
    let episode = match now {
        Some(now) => now.is_episode,
        None => app.now_playing().is_some_and(|now| now.is_episode),
    };
    if episode {
        return Err(Missing::Episode);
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
        Loadable::Loaded(Some(lyrics)) => Ok(Arc::clone(lyrics)),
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
        Missing::Loading => widgets::loading_row(ui, &palette, locale),
        Missing::Offline => widgets::empty_state(
            ui,
            &palette,
            Icon::WifiOff,
            &gettext(locale, "You're offline"),
            &gettext(
                locale,
                "RustiSpot will reconnect automatically when your connection returns.",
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
            ui.horizontal(|ui| {
                if theme::pill_button(ui, &palette, &gettext(locale, "Try again"), false).clicked()
                {
                    app.actions.push(Action::RetryLyrics);
                }
                ui.add_space(8.0);
                // As Spicy's notice: the detail on the clipboard, to paste
                // into a report.
                if theme::pill_button(ui, &palette, &gettext(locale, "Copy details"), false)
                    .clicked()
                {
                    ui.ctx()
                        .copy_text(format!("RustiSpot lyrics fetch failed: {error}"));
                }
            });
        }
        Missing::None => {
            widgets::empty_state(
                ui,
                &palette,
                Icon::Mic,
                &gettext(locale, "No lyrics for this song yet"),
                &gettext(locale, "Spicy Lyrics community syncs are unavailable here."),
            );
            // As Spicy's notice offers: find the song on Spotify.
            if let Some(item) = app.now_playing_item()
                && let Some(url) = crate::util::open_spotify_url(item.uri())
            {
                ui.add_space(8.0);
                if theme::pill_button(ui, &palette, &gettext(locale, "Open in Spotify"), false)
                    .clicked()
                {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
                }
            }
        }
        Missing::Instrumental => widgets::empty_state(
            ui,
            &palette,
            Icon::Music,
            &gettext(locale, "Instrumental"),
            &gettext(locale, "No timed lyrics for this track."),
        ),
        Missing::Dj => {
            let status = app
                .dj_speech_status()
                .unwrap_or_else(|| gettext(locale, "DJ speaking").into_owned());
            widgets::empty_state(
                ui,
                &palette,
                Icon::Mic,
                &status,
                &gettext(locale, "Lyrics aren't available with the DJ"),
            );
        }
        Missing::Episode => widgets::empty_state(
            ui,
            &palette,
            Icon::Mic,
            &gettext(locale, "Podcast episodes don't have lyrics"),
            &gettext(
                locale,
                "Lyrics are only available for songs, not podcast episodes.",
            ),
        ),
    }
}

/// The widths of the loading skeleton's lines, as shares of the lyrics'
/// column: ragged like lyrics, and the same every time.
const SKELETON_WIDTHS: [f32; 16] = [
    0.74, 0.58, 0.86, 0.49, 0.68, 0.81, 0.55, 0.72, 0.63, 0.84, 0.52, 0.77, 0.66, 0.88, 0.57, 0.70,
];

/// Spicy Lyrics' loading skeleton: ragged lines where the words will land,
/// at their size, with a light sweeping down over them, and what is being
/// waited for in the corner. Reduced motion leaves the lines still.
fn loading_skeleton(app: &App, ui: &mut egui::Ui, rect: Rect, look: &stage::Look) {
    if rect.width() < 40.0 || rect.height() < 40.0 {
        return;
    }
    let reduced = app.motion.reduced();
    let now = ui.input(|input| input.time) as f32;
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let left = rect.left() + look.pad_left;
    let column = (rect.width() - look.pad_left - look.pad_right).max(1.0);
    let height = look.font * 0.72;
    let mut top = rect.top()
        + match look.anchor {
            stage::Anchor::Center { .. } => rect.height() * 0.25,
            stage::Anchor::Top(top) => top.min(rect.height() * 0.25),
        };
    let foot = rect.top() + rect.height() * 0.97;
    let fade_from = rect.top() + rect.height() * 0.72;
    for (index, share) in SKELETON_WIDTHS.iter().enumerate() {
        if top > foot {
            break;
        }
        let bar = Rect::from_min_size(pos2(left, top), vec2(column * share, height));
        let shown = ((foot - bar.center().y) / (foot - fade_from)).clamp(0.0, 1.0);
        painter.rect_filled(
            bar,
            look.font * 0.18,
            Color32::from_white_alpha((23.0 * shown) as u8),
        );
        if !reduced {
            // Lines further down trail, so it reads as one diagonal pass.
            let pass = ((now - index as f32 * 0.06) / 1.6).rem_euclid(1.0);
            let shift = 2.0 * motion::Bezier(0.45, 0.0, 0.55, 1.0).ease(pass) - 1.0;
            let light = Color32::from_white_alpha((26.0 * shown) as u8);
            sweep(
                &painter.with_clip_rect(bar.intersect(painter.clip_rect())),
                bar,
                shift,
                light,
            );
        }
        top += height + look.font * 0.62;
    }
    let label = gettext(app.locale, "Loading lyrics");
    let colour = Color32::from_white_alpha(184);
    let text = painter.text(
        pos2(rect.left() + 20.0, rect.bottom() - 18.0),
        egui::Align2::LEFT_BOTTOM,
        &label,
        theme::semibold(13.0),
        colour,
    );
    for dot in 0..3 {
        let lit = if reduced {
            0.6
        } else {
            let t = ((now - dot as f32 * 0.16) / 1.2).rem_euclid(1.0);
            let rise = if t < 0.4 { t / 0.4 } else { (1.0 - t) / 0.6 };
            rise * rise * (3.0 - 2.0 * rise)
        };
        painter.circle_filled(
            pos2(
                text.right() + 7.0 + dot as f32 * 6.5,
                text.bottom() - 5.0 - 2.3 * lit,
            ),
            2.0,
            colour.gamma_multiply(0.25 + 0.75 * lit),
        );
    }
    ui.interact(text, ui.scope_id().with("loading-lyrics"), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label.as_ref()));
    if !reduced {
        ui.ctx().request_repaint();
    }
}

/// A band of `light` across `bar`, moved by `shift` of its width: nothing at
/// its ends, full in the middle tenth.
fn sweep(painter: &egui::Painter, bar: Rect, shift: f32, light: Color32) {
    let mut mesh = egui::Mesh::default();
    for (at, colour) in [
        (0.0, Color32::TRANSPARENT),
        (0.45, light),
        (0.55, light),
        (1.0, Color32::TRANSPARENT),
    ] {
        let x = bar.left() + bar.width() * (at + shift);
        mesh.colored_vertex(pos2(x, bar.top()), colour);
        mesh.colored_vertex(pos2(x, bar.bottom()), colour);
    }
    for i in [0, 2, 4] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 3, i + 2);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// How long a line may be over before the player bar lets go of it.
const BAR_LINE_LINGER_MS: i64 = 3_000;

/// The line being sung now, for the player bar, and how many milliseconds
/// remain until that changes. No line before the first, in an instrumental
/// break, or without timed lyrics for this song.
pub(crate) fn sung_line(app: &App, now: &crate::app::NowPlaying) -> (Option<String>, Option<u64>) {
    if app.lyrics_uri.as_deref() != Some(now.uri.as_str()) {
        return (None, None);
    }
    let Ok(lyrics) = shown_lyrics(app) else {
        return (None, None);
    };
    if !lyrics.synced {
        return (None, None);
    }
    let offset = app.settings.lyrics_offset_ms + app.lyrics_track_offset_ms(now);
    line_at(&lyrics, i64::from(now.position_ms) + i64::from(offset))
}

fn line_at(lyrics: &Lyrics, at: i64) -> (Option<String>, Option<u64>) {
    let starts = |line: &crate::lyrics::Line| line.at_ms.map(i64::from);
    let blank = |line: &crate::lyrics::Line| line.text.trim().is_empty();
    let next = lyrics
        .lines
        .iter()
        .filter_map(starts)
        .find(|start| *start > at);
    let index = lyrics
        .lines
        .iter()
        .rposition(|line| starts(line).is_some_and(|start| start <= at) && !blank(line));
    let current = index.map(|index| &lyrics.lines[index]);
    // A blank line after it says where a line without an end stops.
    let stop = index
        .and_then(|index| {
            lyrics.lines[index + 1..]
                .iter()
                .find(|line| line.at_ms.is_some())
        })
        .filter(|line| blank(line))
        .and_then(starts);
    let over = current.and_then(|line| {
        let end = line.end_ms.map(i64::from).or_else(|| {
            let last = line.syllables.last();
            last.map(|last| i64::from(last.end_ms)).or(stop)
        })?;
        Some(end + BAR_LINE_LINGER_MS)
    });
    let shown = current.filter(|_| over.is_none_or(|over| at < over));
    let change = [next, over.filter(|over| *over > at)]
        .into_iter()
        .flatten()
        .min()
        .map(|then| (then - at) as u64);
    (shown.map(|line| line.text.trim().to_owned()), change)
}

/// The lyric size for a view `width` points wide: Spicy's
/// `clamp(1.85rem, 7cqw, 3.5rem)`, times the Lyrics Size setting.
fn lyric_size(app: &App, width: f32) -> f32 {
    layout::base_font(timeline::Kind::Syllable, width) * app.settings.lyrics_font_size as f32
        / 100.0
}

/// The Now Playing card's lyrics view id.
const PANEL_VIEW: &str = "panel";

/// Whether the No lyrics notice is turned off for `why`: only a song
/// without lyrics goes quiet, never a failure or a load.
fn notice_hidden(app: &App, why: &Missing) -> bool {
    matches!(why, Missing::None) && !app.settings.lyrics_no_lyrics_notice
}

/// The lyrics with their credits, painted into `rect`.
fn lyrics_view(app: &mut App, ui: &mut egui::Ui, rect: Rect, id: &str, mut look: stage::Look) {
    let lyrics = match shown_lyrics(app) {
        Ok(lyrics) => lyrics,
        Err(Missing::Loading) => {
            loading_skeleton(app, ui, rect, &look);
            return;
        }
        // The Now Playing card keeps its notice: it has a switch of its own
        // to leave the card out for such a song.
        Err(why) if id != PANEL_VIEW && notice_hidden(app, &why) => return,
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
    // The card is too small to give its foot away.
    let pinned = if id == PANEL_VIEW || !stage::credits_visible(app, &lyrics) {
        crate::settings::PinnedCredits::Off
    } else {
        app.settings.lyrics_pinned_credits
    };
    // Over what already stands at the foot, such as Up Next's card.
    let foot = (look.mask.1 - 40.0).max(16.0);
    let pin_id = egui::Id::unique(("lyrics-pinned-credits", id));
    if pinned != crate::settings::PinnedCredits::Off {
        // The words end above the pinned rows, as tall as last frame.
        look.foot = foot
            + view
                .data(|data| data.get_temp::<f32>(pin_id))
                .unwrap_or(0.0);
    }
    let shown = stage::show(app, &mut view, rect, id, &lyrics, look);
    #[cfg(any(debug_assertions, feature = "demo"))]
    {
        hud::frame(ui.ctx(), started.elapsed());
        hud::paint(ui, rect);
    }
    let Some(footer) = shown.footer else {
        return;
    };
    let palette = theme::Palette::dark();
    let draw = |view: &mut egui::Ui, at: egui::Pos2, clip: Rect, rows: CreditRows| {
        let mut credits = view.new_child(
            UiBuilder::new()
                .id_salt(rows)
                .max_rect(Rect::from_min_size(at, vec2(footer.width(), 400.0)))
                .layout(Layout::top_down(Align::Min)),
        );
        credits.set_clip_rect(clip);
        let load = app
            .lyrics_load_stats(&lyrics)
            .filter(|_| rows != CreditRows::Writers)
            .filter(|_| app.settings.lyrics_show_credits && app.settings.lyrics_load_stats)
            .map(|stats| LoadLine {
                text: load_stats_line(app.locale, stats.headline, stats.from_cache),
                stats,
            });
        attribution(
            &mut credits,
            &lyrics,
            &palette,
            app.locale,
            shown.finished,
            app.settings.lyrics_refined_credits,
            app.settings.lyrics_credits_follow_last_line,
            load.as_ref(),
            rows,
        );
        credits.min_rect().height()
    };
    let (scrolled, held) = match pinned {
        crate::settings::PinnedCredits::Off => (Some(CreditRows::All), None),
        crate::settings::PinnedCredits::NoWriters => (
            (!lyrics.song_writers.is_empty()).then_some(CreditRows::Writers),
            Some(CreditRows::Source),
        ),
        crate::settings::PinnedCredits::Full => (None, Some(CreditRows::All)),
    };
    match scrolled {
        Some(rows) if footer.top() < rect.bottom() => {
            let height = draw(&mut view, footer.min, clip, rows);
            stage::set_footer_height(ui.ctx(), id, height);
        }
        Some(_) => {}
        None => stage::set_footer_height(ui.ctx(), id, 0.0),
    }
    if let Some(rows) = held {
        let before = view
            .data(|data| data.get_temp::<f32>(pin_id))
            .unwrap_or(0.0);
        let bottom = rect.bottom() - foot;
        let height = draw(&mut view, pos2(footer.left(), bottom - before), clip, rows);
        if (height - before).abs() > 0.5 {
            view.data_mut(|data| data.insert_temp(pin_id, height));
            view.ctx().request_repaint();
        }
    }
}

/// Which of the credits to draw: pinned credits leave some to scroll.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum CreditRows {
    All,
    Writers,
    Source,
}

/// A round, frosted button in `rect`, as Spicy's view controls are.
fn view_control(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    icon: Icon,
    tooltip: &str,
    solid: bool,
) -> egui::Response {
    let response = ui.interact(rect, id, Sense::click());
    let size = rect.width();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tooltip));
    let hovered = response.hovered();
    let lit = crate::motion::fade(ui, response.id, hovered);
    let pressed = crate::motion::fade(
        ui,
        response.id.with("press"),
        response.is_pointer_button_down_on(),
    );
    let scale = 1.0 + 0.05 * lit - 0.11 * pressed;
    let radius = size * 0.5 * scale;
    let look = if hovered {
        &glass::ROUND_HOVER
    } else {
        &glass::ROUND
    };
    glass::paint(
        ui.painter(),
        Rect::from_center_size(rect.center(), egui::Vec2::splat(radius * 2.0)),
        radius,
        look,
        solid,
    );
    let (turn, shift) = pill_nudge(ui, &response, icon);
    if turn == 0.0 && shift == egui::Vec2::ZERO {
        theme::paint_icon(
            ui,
            icon,
            Rect::from_center_size(rect.center(), vec2(18.0, 18.0) * scale),
            18.0 * scale,
            Color32::WHITE,
        );
    } else {
        icon.image(Color32::WHITE, 18.0 * scale)
            .rotate(turn, vec2(0.5, 0.5))
            .paint_at(
                ui,
                Rect::from_center_size(rect.center() + shift, vec2(18.0, 18.0) * scale),
            );
    }
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Whether the Now Playing panel shows its lyrics card: unless it is
/// turned off, or the song has no lyrics to show and the listener asked to
/// leave the card out then. A load or a failure keeps it, so it neither
/// blinks while lyrics arrive nor hides an error.
fn card_shown(app: &App) -> bool {
    app.settings.now_playing_lyrics_card
        && !(app.settings.now_playing_hide_empty_card
            && matches!(
                shown_lyrics(app),
                Err(Missing::None | Missing::Instrumental | Missing::Episode)
            ))
}

/// How far under the card's header its words start: Spicy's compact card's
/// `padding-top: 24px` (`NPVLyrics.css`, CardMode).
const CARD_TOP: f32 = 24.0;

/// The compact lyrics card's side padding and lyric size for a body `w`
/// points wide, before the Lyrics size setting: Spicy's
/// `clamp(0.75rem, 6cqw, 1.75rem)` and `clamp(1.85rem, 6cqw, 2.8rem)`.
fn card_metrics(w: f32) -> (f32, f32) {
    ((w * 0.06).clamp(12.0, 28.0), (w * 0.06).clamp(29.6, 44.8))
}

/// The expanded lyrics card's side padding and lyric size for a body `w`
/// points wide, before the Lyrics size setting: Spicy's `.Expanded`
/// `clamp(1rem, 8cqw, 2.25rem)` and `clamp(2.2rem, 7.5cqw, 3.6rem)`.
fn expanded_card_metrics(w: f32) -> (f32, f32) {
    ((w * 0.08).clamp(16.0, 36.0), (w * 0.075).clamp(35.2, 57.6))
}

/// The card's round controls and the room between them (`.CardControl`
/// 38 px, `gap: var(--space-1)`).
const CARD_CONTROL: f32 = 38.0;
const CARD_CONTROL_GAP: f32 = 4.0;
/// The compact card's header inset, `padding: 8px 16px 0`.
const CARD_HEADER_INSET: egui::Vec2 = vec2(16.0, 8.0);
/// How far under the panel's top the expanded card floats its controls,
/// `top: var(--space-4)`.
const EXPANDED_CONTROLS_TOP: f32 = 16.0;
/// Spicy's expand and collapse: its view transition's 450 ms, on
/// `cubic-bezier(0.22, 1, 0.36, 1)` (`NPVLyrics.css`).
const CARD_MORPH: f32 = 0.45;
/// The words swap at once, the new layout fading in over 260 ms, so the
/// two layouts never ghost over each other.
const CARD_SWAP: f32 = 0.26;

fn card_morph_ease(x: f32) -> f32 {
    motion::Bezier(0.22, 1.0, 0.36, 1.0).ease(x)
}

/// CSS `ease-out`, the swapped words' fade.
fn card_swap_ease(x: f32) -> f32 {
    motion::Bezier(0.0, 0.0, 0.58, 1.0).ease(x)
}

/// A card morph in flight: where it set out from, where it is going and
/// since when. Reversed part-way, it sets out again from the value it shows,
/// as a CSS transition does, instead of jumping to the mirrored curve.
#[derive(Clone, Copy, Debug)]
struct CardTween {
    from: f32,
    to: bool,
    since: f64,
}

impl CardTween {
    fn at_rest(on: bool) -> Self {
        Self {
            from: if on { 1.0 } else { 0.0 },
            to: on,
            since: f64::NEG_INFINITY,
        }
    }

    fn shown(&self, now: f64, seconds: f32, ease: fn(f32) -> f32) -> f32 {
        let goal = if self.to { 1.0 } else { 0.0 };
        let p = if seconds <= 0.0 {
            1.0
        } else {
            ((now - self.since) as f32 / seconds).clamp(0.0, 1.0)
        };
        if p >= 1.0 {
            goal
        } else {
            self.from + (goal - self.from) * ease(p)
        }
    }

    /// Heads for `on` at `now`, and returns the value to show.
    /// `dt` is this frame's length: a retarget counts the current frame,
    /// as egui's bool animation does, so the first frame already moves.
    fn step(&mut self, on: bool, now: f64, dt: f64, seconds: f32, ease: fn(f32) -> f32) -> f32 {
        if seconds <= 0.0 {
            // Landed for good: turning motion back on must not resume an old morph.
            *self = Self::at_rest(on);
        } else if self.to != on {
            *self = Self {
                from: self.shown(now, seconds, ease),
                to: on,
                since: now - dt.max(0.0),
            };
        }
        self.shown(now, seconds, ease)
    }
}

/// The card morph's value this frame, `0.0` compact to `1.0` expanded,
/// asking for frames while it moves. A zero `seconds` lands at once.
fn card_tween(
    ctx: &egui::Context,
    id: egui::Id,
    on: bool,
    seconds: f32,
    ease: fn(f32) -> f32,
) -> f32 {
    let (now, dt) = ctx.input(|input| (input.time, f64::from(input.stable_dt)));
    let mut tween = ctx
        .data(|data| data.get_temp::<CardTween>(id))
        .unwrap_or_else(|| CardTween::at_rest(on));
    let value = tween.step(on, now, dt, seconds, ease);
    ctx.data_mut(|data| data.insert_temp(id, tween));
    if value != if on { 1.0 } else { 0.0 } {
        ctx.request_repaint();
    }
    value
}

/// The card's controls, left to right, `t` of the way from the compact
/// card's header, flush right, to a row centred over the expanded card.
fn card_controls(compact: Rect, full: Rect, t: f32) -> [Rect; 3] {
    let row = 3.0 * CARD_CONTROL + 2.0 * CARD_CONTROL_GAP;
    let docked = pos2(
        compact.right() - CARD_HEADER_INSET.x - row,
        compact.top() + CARD_HEADER_INSET.y,
    );
    let centred = pos2(
        full.center().x - row / 2.0,
        full.top() + EXPANDED_CONTROLS_TOP,
    );
    let left = docked.lerp(centred, t);
    std::array::from_fn(|i| {
        Rect::from_min_size(
            left + vec2(i as f32 * (CARD_CONTROL + CARD_CONTROL_GAP), 0.0),
            vec2(CARD_CONTROL, CARD_CONTROL),
        )
    })
}

/// Where the expanded card's words go: the whole panel, under the floating
/// controls. A notice in their place starts below the controls, which would
/// otherwise cover it.
fn expanded_card_body(full: Rect, notice: bool) -> Rect {
    let mut body = full;
    if notice {
        body.min.y += EXPANDED_CONTROLS_TOP + CARD_CONTROL;
    }
    body
}

/// Where the compact card's words go: under its header, the card's width.
fn compact_card_body(compact: Rect) -> Rect {
    Rect::from_min_max(
        pos2(
            compact.left(),
            compact.top() + CARD_HEADER_INSET.y + CARD_CONTROL,
        ),
        compact.max,
    )
}

/// The room the compact card takes in the panel's column: its width, and
/// `rest` points tall but never under 120.
fn card_place(ui: &mut egui::Ui, rest: f32) -> Rect {
    let card = Rect::from_min_size(
        pos2(ui.max_rect().left(), ui.cursor().top()),
        vec2(ui.available_width(), rest.max(120.0)),
    );
    ui.advance_cursor_after_rect(card);
    card
}

/// The words in Spicy Lyrics' frosted card, `t` of the way from its
/// `compact` place under the song to filling the panel (`full`), Spicy's
/// Expand Lyrics. The words are laid out once for where the card is going
/// (`expanded`) and clipped to the card as it grows or shrinks, fading in
/// by `swap`; the controls glide between the header and a centred row.
fn lyrics_card(
    app: &mut App,
    ui: &mut egui::Ui,
    compact: Rect,
    full: Rect,
    t: f32,
    expanded: bool,
    swap: f32,
) {
    let locale = app.locale;
    let card = compact.lerp_towards(&full, t);
    let clip = card.intersect(ui.clip_rect());
    let painter = ui.painter().with_clip_rect(clip);
    // The card: rgba(255,255,255,0.07) with the panel's continuous corners
    // one level in. Expanded, it has no plate of its own: the panel's
    // backdrop shows through, as Spicy's `background: transparent`.
    if t < 1.0 {
        painter.add(super::shape::filled(
            card,
            super::INNER_CARD_RADIUS * (1.0 - t),
            Color32::from_white_alpha(18).gamma_multiply(1.0 - t),
        ));
    }
    let controls = card_controls(compact, full, t);
    // The title takes what the controls leave, so a narrow panel or a long
    // translation ends in an ellipsis rather than under the buttons.
    if t < 1.0 {
        let header = Rect::from_min_max(
            card.min + CARD_HEADER_INSET,
            pos2(
                controls[0].left() - 8.0,
                card.top() + CARD_HEADER_INSET.y + CARD_CONTROL,
            ),
        );
        if header.width() > 0.0 {
            let mut title = ui.new_child(
                UiBuilder::new()
                    .max_rect(header)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            title.set_clip_rect(header.intersect(clip));
            title.multiply_opacity(1.0 - t);
            title.add(
                egui::Label::new(
                    egui::RichText::new(gettext(locale, "Lyrics"))
                        .font(theme::bold(16.0))
                        .color(Color32::WHITE),
                )
                .truncate(),
            );
        }
    }
    let body = if expanded {
        expanded_card_body(full, shown_lyrics(app).is_err())
    } else {
        compact_card_body(compact)
    };
    let (side, size, anchor) = if expanded {
        let (side, size) = expanded_card_metrics(body.width());
        // Spicy's expanded card starts its words 26.7% down
        // (`padding-top: 26.7cqh`), under the floating controls.
        (side, size, stage::Anchor::Top(body.height() * 0.267))
    } else {
        let (side, size) = card_metrics(body.width());
        // Spicy's compact card starts its words 24 px under the header; the
        // 26.7% drop is its expanded card's, so a song that opens on the
        // interlude dots no longer leaves a quarter of the card empty
        // (ROADMAP 7.4).
        (side, size, stage::Anchor::Top(CARD_TOP))
    };
    let look = stage::Look {
        font: size * app.settings.lyrics_font_size as f32 / 100.0,
        pad_left: side,
        pad_right: side,
        line_end_pad: 0.0,
        anchor,
        // `mask-image` 8 px -> 28 px at top and bottom.
        mask: (8.0, 28.0),
        foot: 0.0,
        minimal: false,
        // The compact card leaves the wheel to the panel, which scrolls past
        // it; expanded, nothing else scrolls.
        wheel: expanded,
    };
    let mut words = ui.new_child(UiBuilder::new().max_rect(body));
    words.set_clip_rect(body.intersect(clip));
    words.multiply_opacity(if expanded { swap } else { 1.0 - swap });
    lyrics_view(app, &mut words, body, PANEL_VIEW, look);

    // Over the words, which run under them once the card is expanded.
    let id = egui::Id::unique("now-playing-lyrics-card");
    let mut buttons = ui.new_child(UiBuilder::new().max_rect(card));
    buttons.set_clip_rect(clip);
    // Spicy's card controls rest hidden: 0.7 while the pointer is over the
    // panel, full over the controls, while one has focus or the gear's
    // popup is open. They stay hit targets while hidden.
    let held_id = id.with("held");
    let held = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(held_id))
        .unwrap_or(false);
    let rest = ui.ctx().animate_value_with_time(
        id.with("rest"),
        page_pill_target(
            ui.ctx().pointer_hover_pos(),
            full,
            controls[0].union(controls[2]).expand(4.0),
            held,
        ),
        crate::motion::seconds(ui.ctx(), 0.3),
    );
    buttons.multiply_opacity(rest);
    let settings = view_control(
        &mut buttons,
        controls[0],
        id.with("settings"),
        Icon::Settings,
        &gettext(locale, "Lyrics settings"),
        app.settings.lyrics_low_performance,
    );
    lyrics_settings_popup(app, &settings);
    let (icon, tip) = if expanded {
        (Icon::ChevronsDownUp, gettext(locale, "Collapse lyrics"))
    } else {
        (Icon::ChevronsUpDown, gettext(locale, "Expand lyrics"))
    };
    let grow = view_control(
        &mut buttons,
        controls[1],
        id.with("expand"),
        icon,
        &tip,
        app.settings.lyrics_low_performance,
    );
    // Spicy's card opens its lyrics page here (`NPVCardExpand`, OpenPage):
    // the Lyrics view, with Now Playing beside it. Full screen stays on `F`
    // and the view's own controls.
    let open_view = view_control(
        &mut buttons,
        controls[2],
        id.with("open-view"),
        Icon::PanelRightOpen,
        &gettext(locale, "Lyrics view"),
        app.settings.lyrics_low_performance,
    );
    let held = [&settings, &grow, &open_view]
        .iter()
        .any(|response| response.has_focus())
        || egui::Popup::is_id_open(ui.ctx(), settings.id.with("quick"));
    ui.ctx().data_mut(|data| data.insert_temp(held_id, held));
    if grow.clicked() {
        app.actions.push(Action::ToggleNowPlayingLyricsExpanded);
    }
    if open_view.clicked() {
        app.actions.push(Action::ToggleLyricsPanel);
    }
}

/// The gear's quick popup: style, size, line spacing and credits, plus
/// "All settings…" for the rest, as Spicy's sheet leads with the few that
/// matter.
fn lyrics_settings_popup(app: &mut App, response: &egui::Response) {
    let palette = theme::Palette::dark();
    let locale = app.locale;
    let reduced = app.motion.reduced();
    let id = response.id.with("quick");
    fastframe_ui::Menu::new()
        .id(id)
        .close_on_click_outside(true)
        .show(response, |menu| {
            let mut changed = false;
            {
                let ui = menu.ui();
                ui.set_width(230.0);
                let s = &mut app.settings;
                let styles = crate::settings::LyricsStyle::ALL;
                let labels: Vec<String> = styles
                    .iter()
                    .map(|style| style.label(locale).to_string())
                    .collect();
                let chosen = styles.iter().position(|style| *style == s.lyrics_style);
                if let Some(i) =
                    widgets::segmented(ui, &palette, id.with("style"), &labels, chosen, reduced)
                {
                    s.lyrics_style = styles[i];
                    changed = true;
                }
                ui.add_space(8.0);
                theme::text(
                    ui,
                    &*gettext(locale, "Lyrics size"),
                    theme::medium(13.0),
                    palette.secondary,
                );
                if ui
                    .add(egui::Slider::new(&mut s.lyrics_font_size, 60..=200).suffix("%"))
                    .changed()
                {
                    changed = true;
                }
                ui.add_space(4.0);
                theme::text(
                    ui,
                    &*gettext(locale, "Line spacing"),
                    theme::medium(13.0),
                    palette.secondary,
                );
                if ui
                    .add(egui::Slider::new(&mut s.lyrics_line_spacing, 50..=200).suffix("%"))
                    .changed()
                {
                    changed = true;
                }
                ui.add_space(4.0);
                if widgets::switch(
                    ui,
                    &palette,
                    &gettext(locale, "Show credits"),
                    &mut s.lyrics_show_credits,
                )
                .changed()
                {
                    changed = true;
                }
            }
            if changed {
                app.actions.push(Action::SettingsChanged);
            }
            widgets::menu_separator(menu, &palette);
            if widgets::menu_item(
                menu,
                &palette,
                Some(Icon::Settings),
                &gettext(locale, "All settings…"),
            ) {
                settings_window::open(menu.ui().ctx());
            }
        });
}

pub fn fullscreen(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(Color32::BLACK))
        .show(ui, |ui| {
            theme::apply_local(ui, &theme::Palette::dark());
            let rect = ui.max_rect();
            background(app, ui, rect);
            fullscreen_page(app, ui, rect);
        });
}

/// The Now Playing panel, Spotify's: the song over Kawarp, the playing
/// context's name between a collapse button and the view buttons. Beside a
/// page the cover sits over the lyrics card; beside the Lyrics view, which
/// already shows the words, a Canvas fills the panel's top edge to edge, and
/// Next up and the artist follow under the song.
/// It slides in as `open` turns on and out as it turns off.
pub fn now_playing_side_panel(app: &mut App, ui: &mut egui::Ui, open: bool) {
    let palette = theme::Palette::dark();
    let locale = app.locale;
    let fit = super::yielding_panel(
        ui,
        "now-playing-panel",
        theme::SIDE_PANEL_MIN_WIDTH..=640.0,
        app.settings.lyrics_width,
        ui.available_width() - super::topbar::least_width(ui.ctx()),
    );
    let mut shown = open;
    let response = egui::Panel::right("now-playing-panel")
        .drag_to_open(false)
        .resizable(true)
        .default_size(app.settings.lyrics_width)
        .size_range(fit.range.clone())
        .show_separator_line(false)
        .frame(Frame::new().fill(app.palette.window).inner_margin(Margin {
            left: 16 + PANEL_GAP as i8,
            right: 16 + PANEL_GAP as i8,
            top: 12 + PANEL_GAP as i8,
            // The column scrolls to the card's own edge, so what scrolls
            // under it ends in the card's rounded corners, not in a straight
            // cut above them; the column keeps the margin as its last space.
            bottom: PANEL_GAP as i8,
        }))
        .show_collapsible(ui, &mut shown, |ui| {
            theme::apply_local(ui, &palette);
            let outer = ui
                .max_rect()
                .expand2(vec2(16.0, 0.0) + vec2(PANEL_GAP, PANEL_GAP));
            let outer = Rect::from_min_max(outer.min - vec2(0.0, 12.0), outer.max);
            // Spotify's seam: a black gap all round, the panel a rounded card.
            let back = super::side_card(outer);
            let now = app.now_playing();
            if now.is_some() && app.settings.now_playing_background {
                styled_background(app, ui, back, (2.65, 0.6));
            } else {
                ui.painter().rect_filled(back, 0, app.palette.panel);
            }
            let card = !app.show_lyrics_panel;
            // Spicy's Expand Lyrics: the card grows over the whole panel, the
            // header, the song and Next up fading out under it.
            let card_open = card && now.is_some() && card_shown(app);
            let expanded = card_open && app.now_playing_lyrics_expanded;
            let (t, swap) = panel_card_motion(app, ui, expanded, card_open);
            // A click on the Canvas grows it over the panel, the lyrics card
            // fading away under it; another brings the card back.
            let grow = canvas_expansion(
                app.motion.reduced(),
                ui.ctx(),
                panel_canvas_key(),
                now.is_some() && !expanded && canvas_cover::ready(app, ui.ctx()),
                now.as_ref().map_or("", |now| now.uri.as_str()),
            );
            let (stage, stage_shown) =
                panel_canvas_stage(app, ui, back, card, now.is_some(), t, grow);
            let window_controls = super::window_controls_reservation(
                ui.ctx(),
                app.show_queue_panel || app.show_friends_panel,
                app.show_now_playing_panel,
                ui.available_width(),
            );
            ui.add_space(window_controls.now_playing_top);
            // The expanded card fills the panel under the window's controls.
            let full = Rect::from_min_max(
                pos2(back.left(), back.top() + window_controls.now_playing_top),
                back.max,
            );
            let place_id = panel_card_place_id();
            // Fully expanded, only the card is drawn; until then the panel
            // fades out from under it, keeping its scroll.
            if t < 1.0 {
                ui.scope(|ui| {
                    ui.multiply_opacity(1.0 - t);
                    panel_header(app, ui, &palette, card);
                    ui.add_space(12.0);
                    let Some(now) = &now else {
                        widgets::empty_state(
                            ui,
                            &palette,
                            Icon::Music,
                            &gettext(locale, "Nothing playing"),
                            &gettext(locale, "Pick a song, album, or playlist"),
                        );
                        return;
                    };
                    let viewport = ui.available_height();
                    let song_top = stage.bottom() - 64.0;
                    // The column scrolls under its header: beside a page the
                    // lyrics card fills the first screen with Next up and the
                    // artist under it, and a tall Canvas never pushes Next up
                    // out of reach. egui's edge fade paints a flat colour,
                    // which shows as a grey band over Kawarp, so it is off
                    // here. The column scrolls by wheel and trackpad without a
                    // bar, as Spicy's and Spotify's do: egui draws its bar over
                    // the cover and the song's title.
                    ui.spacing_mut().scroll.fade.strength = 0.0;
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| {
                            let top = ui.cursor().top();
                            let width = ui.available_width();
                            let side = if card_open {
                                width.min((viewport - 76.0 - 240.0).max(96.0))
                            } else {
                                width
                            };
                            let stage_hit =
                                song_block(app, ui, now, &palette, side, stage_shown, song_top);
                            let mut card_hit = None;
                            if card_open && grow < 1.0 {
                                ui.add_space(14.0);
                                let used = ui.cursor().top() - top;
                                let card = ui.scope(|ui| {
                                    ui.multiply_opacity(1.0 - grow);
                                    panel_inline_lyrics(
                                        app,
                                        ui,
                                        viewport - used,
                                        full,
                                        t,
                                        expanded,
                                    );
                                });
                                // While the card fades it is the Canvas under
                                // the pointer: a click there turns it back,
                                // instead of reaching the fading words.
                                if grow > 0.0 {
                                    card_hit = Some(canvas_accessible(
                                        ui.interact(
                                            card.response.rect,
                                            ui.scope_id().with("now-playing-fading-card"),
                                            Sense::click(),
                                        ),
                                        panel_canvas_key(),
                                        locale,
                                    ));
                                }
                            }
                            if let Some(stage_hit) = stage_hit {
                                let hits: Vec<&egui::Response> = std::iter::once(&stage_hit)
                                    .chain(card_hit.as_ref())
                                    .collect();
                                canvas_click(&mut app.actions, &hits, panel_canvas_key());
                                for hit in hits {
                                    canvas_focus(hit);
                                }
                            }
                            if grow < 1.0 {
                                ui.add_enabled_ui(grow == 0.0, |ui| {
                                    ui.multiply_opacity(1.0 - grow);
                                    ui.add_space(18.0);
                                    next_up_card(app, ui, now, &palette, locale);
                                    ui.add_space(12.0);
                                    artist_card(app, ui, now, &palette, locale);
                                    ui.add_space(8.0 + PANEL_BOTTOM_MARGIN);
                                });
                            }
                        });
                });
            }
            if card_open && (expanded || t > 0.0) {
                // Before the column first lays the card out, it grows from
                // the panel itself.
                let place = ui
                    .ctx()
                    .data(|data| data.get_temp::<Rect>(place_id))
                    .unwrap_or(full);
                let mut over = ui.new_child(UiBuilder::new().max_rect(back));
                over.set_clip_rect(back.intersect(ui.clip_rect()));
                lyrics_card(app, &mut over, place, full, t, expanded, swap);
            }
            // With the column gone under the expanded card nothing else takes
            // the panel's width, and the panel would shrink to its content.
            ui.expand_to_include_rect(ui.max_rect());
            round_corners(
                &ui.painter().with_clip_rect(outer),
                back,
                app.palette.window,
            );
        });
    let Some(response) = response else {
        return;
    };
    let current_width = response.response.rect.width();
    if (app.settings.lyrics_width - current_width).abs() > 1.0
        && super::panel_settled(ui, "now-playing-panel", open)
        && super::panel_width_chosen(ui, "now-playing-panel", &fit)
    {
        app.settings.lyrics_width = current_width;
        app.actions.push(Action::SettingsChanged);
    }
}

fn panel_card_motion(app: &App, ui: &egui::Ui, expanded: bool, card_open: bool) -> (f32, f32) {
    let reduced = app.motion.reduced();
    // Closed under another view, the card rests at once, so the column it
    // covered comes straight back.
    let still = reduced || !card_open;
    let t = card_tween(
        ui.ctx(),
        egui::Id::unique("now-playing-lyrics-expand"),
        expanded,
        if still { 0.0 } else { CARD_MORPH },
        card_morph_ease,
    );
    let swap = card_tween(
        ui.ctx(),
        egui::Id::unique("now-playing-lyrics-swap"),
        expanded,
        if still { 0.0 } else { CARD_SWAP },
        card_swap_ease,
    );
    (t, swap)
}

fn panel_canvas_stage(
    app: &App,
    ui: &egui::Ui,
    back: Rect,
    card: bool,
    playing: bool,
    t: f32,
    grow: f32,
) -> (Rect, f32) {
    // The Canvas stage: the loop fills the panel's top, fading into
    // the backdrop under the song, with the header over it.
    let stage_shown = ui.ctx().animate_value_with_time(
        egui::Id::unique("now-playing-canvas-stage"),
        if canvas_cover::ready(app, ui.ctx()) {
            1.0
        } else {
            0.0
        },
        crate::motion::seconds(ui.ctx(), 0.35),
    );
    // Beside a page the lyrics card needs room under the song.
    // Expanded by a click, it fills the panel, fading only at its foot.
    let reach = egui::lerp(if card { 0.5 } else { 0.72 }..=1.0, grow);
    let fit = egui::lerp(back.width() * 16.0 / 9.0..=back.height(), grow);
    let stage_h = fit.min(back.height() * reach);
    let stage = Rect::from_min_size(back.min, vec2(back.width(), stage_h));
    let fade_from = egui::lerp(0.6..=0.85, grow);
    if playing && t < 1.0 {
        let shapes = canvas_cover::stage_shapes(app, ui, stage, stage_shown, move |_, y| {
            1.0 - canvas_cover::smoothstep(fade_from, 1.0, y)
        });
        if !shapes.is_empty() {
            let mut painter = ui.painter().with_clip_rect(back);
            painter.multiply_opacity(1.0 - t);
            painter.extend(shapes);
            // A scrim keeps the header readable over a bright loop.
            let scrim = Rect::from_min_size(stage.min, vec2(stage.width(), 96.0));
            gradient(&painter, scrim, Color32::from_black_alpha(110), 0.0);
        }
    }
    (stage, stage_shown)
}

fn panel_card_place_id() -> egui::Id {
    egui::Id::unique("now-playing-lyrics-card-place")
}

fn panel_inline_lyrics(
    app: &mut App,
    ui: &mut egui::Ui,
    remaining: f32,
    full: Rect,
    t: f32,
    expanded: bool,
) {
    // Leave a little of Next up visible under the card.
    let place = card_place(ui, remaining - 28.0);
    let place_id = panel_card_place_id();
    ui.ctx().data_mut(|data| data.insert_temp(place_id, place));
    // During the transition the card is drawn over the whole panel.
    if t == 0.0 && !expanded {
        lyrics_card(app, ui, place, full, 0.0, false, 0.0);
    }
}

/// The folded Now Playing panel: a thin strip at the window's edge with an
/// arrow pointing out, lit as the pointer comes near; a click unfolds it.
pub fn collapsed_now_playing_strip(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    // Spotify's folded panel: a sliver of its own background with an arrow
    // pointing out, opening a little under the pointer.
    let hover_id = egui::Id::unique("now-playing-strip-lit");
    let lit = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(hover_id))
        .unwrap_or(0.0);
    egui::Panel::right("now-playing-strip")
        .exact_size(PANEL_GAP * 2.0 + 24.0 + 10.0 * lit)
        .resizable(false)
        .show_separator_line(false)
        .frame(Frame::new().fill(app.palette.window))
        .show(ui, |ui| {
            let outer = ui.max_rect();
            let strip = super::side_card(outer);
            let response = ui
                .interact(strip, ui.scope_id().with("unfold"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(gettext(app.locale, "Show Now Playing view"));
            let lit = ui.ctx().animate_bool_with_time(
                ui.scope_id().with("unfold-lit"),
                response.hovered(),
                crate::motion::seconds(ui.ctx(), 0.22),
            );
            ui.ctx().data_mut(|data| data.insert_temp(hover_id, lit));
            // Folded, the panel is a plain black sliver: the cover's colours
            // belong to the open panel, and a strip of them only flickers as
            // songs change.
            ui.painter().rect_filled(
                strip,
                0,
                Color32::from_gray(10).lerp_to_gamma(Color32::from_gray(26), lit),
            );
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
/// where the loop fades out, at `song_top`. Over a Canvas it returns the
/// click area over the loop.
fn song_block(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    palette: &theme::Palette,
    side: f32,
    stage: f32,
    song_top: f32,
) -> Option<egui::Response> {
    let locale = app.locale;
    let art_side = side * (1.0 - stage);
    if art_side >= 1.0 {
        now_playing_cover(app, ui, now, palette, side, art_side);
        return None;
    }
    let header = ui.cursor().top();
    ui.add_space((song_top - header).max(0.0));
    let hit = Rect::from_min_max(
        pos2(ui.max_rect().left(), header),
        pos2(ui.max_rect().right(), ui.cursor().top()),
    );
    // A click shows the loop alone or brings the words back; a double
    // click plays or pauses. The caller handles it, with the fading card.
    let response = canvas_accessible(
        ui.interact(hit, ui.scope_id().with("now-playing-stage"), Sense::click()),
        panel_canvas_key(),
        locale,
    );
    song_row(app, ui, now, palette);
    Some(response)
}

/// The black gap between the page and the Now Playing panel.
const PANEL_GAP: f32 = super::CARD_GAP;
/// The room under the panel's column once it has scrolled to its end.
const PANEL_BOTTOM_MARGIN: f32 = 12.0;

/// Rounds `rect`'s corners by painting the black around them.
fn round_corners(painter: &egui::Painter, rect: Rect, around: Color32) {
    super::round_card_corners(painter, rect, around);
}

/// A fade from `top` at `rect`'s top to nothing at its bottom, with its top
/// corners rounded by `radius` like the artwork under it, so no square of
/// the fade shows outside the artwork's corners.
fn top_fade(painter: &egui::Painter, rect: Rect, radius: f32, top: Color32) {
    painter.add(egui::Shape::mesh(top_fade_mesh(rect, radius, top)));
}

/// [`top_fade`]'s mesh: a fan over the outline, each point coloured by its
/// height, which a triangle carries exactly since the fade is linear.
fn top_fade_mesh(rect: Rect, radius: f32, top: Color32) -> egui::Mesh {
    const STEPS: usize = 8;
    let radius = radius.clamp(0.0, rect.width().min(rect.height()) / 2.0);
    let colour = |y: f32| {
        let t = ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        top.gamma_multiply(1.0 - t)
    };
    let arc = |centre: egui::Pos2, from: f32| {
        (0..=STEPS).map(move |step| {
            let angle = from + step as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
            centre + radius * vec2(angle.cos(), angle.sin())
        })
    };
    let mut outline: Vec<egui::Pos2> = Vec::with_capacity(2 * STEPS + 4);
    outline.push(rect.left_bottom());
    outline.extend(arc(
        pos2(rect.left() + radius, rect.top() + radius),
        std::f32::consts::PI,
    ));
    outline.extend(arc(
        pos2(rect.right() - radius, rect.top() + radius),
        -std::f32::consts::FRAC_PI_2,
    ));
    outline.push(rect.right_bottom());
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), colour(rect.center().y));
    for point in &outline {
        mesh.colored_vertex(*point, colour(point.y));
    }
    let count = outline.len() as u32;
    for index in 0..count {
        mesh.add_triangle(0, 1 + index, 1 + (index + 1) % count);
    }
    mesh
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

/// The panel's header, Spotify's: the playing context's name from the left
/// edge, after the collapse button while that shows, then More and full
/// screen on the right. Beside a page the header's full screen button opens
/// the Lyrics view; beside it, full screen.
fn panel_header(app: &mut App, ui: &mut egui::Ui, palette: &theme::Palette, card: bool) {
    let locale = app.locale;
    let mut collapse = false;
    let mut expand = false;
    // The header's buttons rest hidden as the card's do: 0.7 over the
    // panel, full over the header's row, while one has focus or its menu is
    // open. The title stays.
    let id = egui::Id::unique("now-playing-panel-header");
    let (row, held) = ui
        .ctx()
        .data(|data| data.get_temp::<(Rect, bool)>(id))
        .unwrap_or((Rect::NOTHING, false));
    let rest = ui.ctx().animate_value_with_time(
        id.with("rest"),
        page_pill_target(ui.ctx().pointer_hover_pos(), ui.max_rect(), row, held),
        crate::motion::seconds(ui.ctx(), 0.3),
    );
    let focused = std::cell::Cell::new(false);
    let button = |ui: &mut egui::Ui, icon: Icon, size: f32, tip: &str| {
        let response = ui
            .scope(|ui| {
                ui.multiply_opacity(rest);
                theme::icon_button(ui, icon, size, palette.secondary, palette.text, tip)
            })
            .inner;
        focused.set(focused.get() || response.has_focus());
        response
    };
    let name = app
        .playing_from()
        .map(|from| from.name)
        .unwrap_or_else(|| gettext(locale, "Now playing").to_string());
    let reduced = app.motion.reduced();
    let top = ui.cursor().top();
    egui::Sides::new().shrink_left().spacing(6.0).show(
        ui,
        |ui| {
            let hide = button(
                ui,
                Icon::PanelRightClose,
                20.0,
                &gettext(locale, "Hide Now Playing view"),
            );
            collapse = hide.clicked();
            // The name starts at the panel's left edge, over the song's title,
            // and makes way for the button as it fades in, as Spotify's does.
            let room = ui.available_rect_before_wrap();
            let left = egui::lerp(hide.rect.left()..=room.left(), (rest / 0.7).min(1.0));
            let mut title = ui.new_child(
                UiBuilder::new()
                    .max_rect(Rect::from_x_y_ranges(
                        left..=room.right(),
                        hide.rect.y_range(),
                    ))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            // Fit ordinary playlist names even with both trailing buttons.
            // Longer names scroll, with the full name available on hover.
            let width =
                crate::bidi::layout_line(ui.painter(), &name, theme::bold(16.), palette.text)
                    .size()
                    .x;
            let size = (16. * room.width() / width.max(1.)).clamp(13., 16.);
            widgets::marquee_line(&mut title, &name, theme::bold(size), palette.text, reduced);
            ui.advance_cursor_after_rect(title.min_rect());
        },
        |ui| {
            let tip = if card {
                gettext(locale, "Expand Now Playing view")
            } else {
                gettext(locale, "Full screen lyrics")
            };
            expand = button(ui, Icon::Maximize, 18.0, &tip).clicked();
            if let Some(item) = app.now_playing_item() {
                let more = button(ui, Icon::Ellipsis, 18.0, &gettext(locale, "More"));
                let context = app.editable_context_playlist();
                // No lyrics to reload while the DJ speaks (`shown_lyrics`).
                let speaking = app.dj().speaking;
                fastframe_ui::Menu::new().show(&more, |menu| {
                    widgets::item_menu(menu, app, &item, context.as_ref(), None);
                    widgets::menu_separator(menu, palette);
                    if !speaking {
                        lyrics_menu(app, menu, palette);
                    }
                    // Spicy's resync: drop this song's lyrics and cached
                    // answers and ask every source again.
                    if !speaking
                        && widgets::menu_item(
                            menu,
                            palette,
                            Some(Icon::Refresh),
                            &gettext(locale, "Reload lyrics"),
                        )
                    {
                        app.actions.push(Action::ReloadLyrics);
                    }
                });
            }
        },
    );
    let row = Rect::from_x_y_ranges(ui.max_rect().x_range(), top..=ui.min_rect().bottom());
    let held = focused.get() || egui::Popup::is_any_open(ui.ctx());
    ui.ctx().data_mut(|data| data.insert_temp(id, (row, held)));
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

/// Translating and sharing the playing song's words, when it has any.
fn lyrics_menu(app: &mut App, menu: &mut fastframe_ui::MenuUi<'_>, palette: &theme::Palette) {
    let locale = app.locale;
    if !matches!(&app.lyrics, crate::model::Loadable::Loaded(Some(lyrics)) if !lyrics.instrumental)
    {
        return;
    }
    let on = app.settings.lyrics_translate;
    let label = if on {
        gettext(locale, "Show the original words only")
    } else {
        gettext(locale, "Translate lyrics")
    };
    if widgets::menu_item(menu, palette, Some(Icon::Languages), &label) {
        app.actions.push(Action::TranslateLyrics(!on));
    }
    let share = gettext(locale, "Share lyrics");
    if widgets::menu_item(menu, palette, Some(Icon::Image), &share) {
        app.actions.push(Action::ShareLyrics);
    }
}

/// How long the rest of the queue plays, Queue Time's sum of what is left of
/// the playing song and every song after it.
fn queue_time_left(app: &App, now: &crate::app::NowPlaying) -> Option<u64> {
    // The held song does not play down while the DJ speaks over it.
    if app.dj().speaking {
        return None;
    }
    let queue = app.queue.get()?;
    let rest = u64::from(now.duration_ms.saturating_sub(now.position_ms));
    let after: u64 = queue
        .queue
        .iter()
        .map(|item| u64::from(item.duration_ms()))
        .sum();
    (after > 0).then_some(rest + after)
}

/// The last stretch of a song, in milliseconds, where the Up Next card
/// shows at the foot of the lyrics, as Spicy Lyrics' does.
const NEXT_UP_WINDOW_MS: u32 = 30_000;

/// The card's height: the cover plus its padding.
const NEXT_UP_CARD_H: f32 = 64.0;

/// The song queued after the playing one, held while the card fades out.
#[derive(Clone)]
struct PeekEntry {
    name: String,
    subtitle: String,
    image: Option<String>,
}

/// The song queued next, if any. None while the DJ speaks: what it plays
/// next is its own choice, and the queue it reports then is stale.
fn next_up_entry(app: &App) -> Option<PeekEntry> {
    if app.dj().speaking {
        return None;
    }
    let queue = app.queue.get()?;
    // The first future entry, even a queued copy of the playing song: that
    // copy is what plays next, and starting it removes only that occurrence.
    let item = queue.queue.first()?;
    Some(PeekEntry {
        name: item.name().to_string(),
        subtitle: item.subtitle(),
        image: app.item_image(item, 96).map(|url| url.into_owned()),
    })
}

/// Whether the song has this little left, the Up Next card's window.
fn next_up_due(now: &crate::app::NowPlaying) -> bool {
    now.repeat != crate::player::RepeatMode::Track
        && now.duration_ms > 0
        && now.duration_ms.saturating_sub(now.position_ms) <= NEXT_UP_WINDOW_MS
}

/// How much to lift the lyrics' bottom fade while the Up Next card shows,
/// so the last lines dissolve above it; 0 when the card is hidden.
fn next_up_peek_height(app: &App, ctx: &egui::Context) -> f32 {
    let mut owned = None;
    let due = app
        .frame_now_or_owned(&mut owned)
        .is_some_and(|now| next_up_due(now) && next_up_entry(app).is_some());
    // The same eased value the card fades with, so the lyrics' fade follows
    // the card out instead of snapping back when it stops being due.
    let shown = ctx.animate_value_with_time(
        next_up_key().with("shown"),
        f32::from(due),
        crate::motion::seconds(ctx, 0.28),
    );
    (NEXT_UP_CARD_H + 10.0) * shown
}

/// The card's state key. One card shows at a time, so every surface shares
/// it, and the lyrics' mask can read the same fade the card is drawn with.
fn next_up_key() -> egui::Id {
    egui::Id::unique("next-up-peek")
}

/// Spicy Lyrics' Up Next card: the song queued next, as plain type beside
/// its cover at the foot of the lyrics once [`NEXT_UP_WINDOW_MS`] of the
/// song is left. Display only; it fades in and out over 0.28 s. `inset` is
/// the side inset the lyrics' lines keep, where the card starts.
fn next_up_peek(app: &mut App, ui: &mut egui::Ui, body: Rect, inset: f32) {
    let locale = app.locale;
    let mut owned = None;
    let Some(now) = app.frame_now_or_owned(&mut owned) else {
        return;
    };
    let next = next_up_entry(app);
    let key = next_up_key();
    if app.dj().speaking {
        // Speech drops the card at once, rather than fading out a song the
        // DJ may not play.
        ui.ctx().data_mut(|d| d.insert_temp(key, None::<PeekEntry>));
        return;
    }
    // Held while the card fades out, so an emptying queue does not blink it.
    let mut held: Option<PeekEntry> = ui.ctx().data(|d| d.get_temp(key));
    if let Some(next) = &next {
        held = Some(next.clone());
    }
    let due = next.is_some() && next_up_due(now);
    if due && matches!(app.queue, Loadable::NotLoaded) {
        app.actions.push(Action::RefreshQueue);
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, held.clone()));
    let Some(entry) = held else { return };
    let shown = ui.ctx().animate_value_with_time(
        key.with("shown"),
        if due { 1.0 } else { 0.0 },
        crate::motion::seconds(ui.ctx(), 0.28),
    );
    if shown <= 0.0 {
        if !due {
            ui.ctx().data_mut(|d| d.insert_temp(key, None::<PeekEntry>));
        }
        return;
    }
    let palette = theme::Palette::dark();
    let reduced = app.motion.reduced();
    let art = 48.0;
    let gap = 12.0;
    let left = body.left() + inset;
    let max_w = (body.right() - inset - left).clamp(140.0, 360.0);
    // The reveal: the card rises a little into place as it fades in.
    let rise = (1.0 - shown) * 8.0;
    let card = Rect::from_min_size(
        pos2(left, body.bottom() - 10.0 - NEXT_UP_CARD_H + rise),
        vec2(max_w, NEXT_UP_CARD_H),
    );
    // The card holds its own box while it shows, so a click meant for it does
    // not fall through to the faded lines under it.
    ui.interact(card, key.with("card"), Sense::click());
    // A scrim fades the last lines into the card while it shows.
    let scrim = Rect::from_min_max(
        pos2(body.left(), (card.top() - 72.0).max(body.top())),
        pos2(body.right(), body.bottom()),
    );
    let mut mesh = egui::Mesh::default();
    let top = Color32::from_black_alpha(0);
    let bottom = Color32::from_black_alpha((150.0 * shown) as u8);
    mesh.colored_vertex(scrim.left_top(), top);
    mesh.colored_vertex(scrim.right_top(), top);
    mesh.colored_vertex(scrim.left_bottom(), bottom);
    mesh.colored_vertex(scrim.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter()
        .with_clip_rect(body)
        .add(egui::Shape::mesh(mesh));
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                card.min + vec2(8.0, 8.0),
                vec2(card.width() - 16.0, art),
            ))
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.multiply_opacity(shown);
    row.spacing_mut().item_spacing.x = gap;
    let (art_rect, _) = row.allocate_exact_size(vec2(art, art), Sense::hover());
    widgets::paint_cover(
        &row,
        &palette,
        entry.image.as_deref(),
        art_rect,
        6.0,
        Icon::Music,
        Some(app.backend.art()),
    );
    let text_rect = Rect::from_min_max(
        pos2(art_rect.right() + gap, card.top() + 8.0),
        pos2(card.right() - 8.0, card.bottom() - 8.0),
    );
    let mut words = ui.new_child(
        UiBuilder::new()
            .max_rect(text_rect)
            .layout(Layout::top_down(Align::Min).with_main_align(Align::Center)),
    );
    words.multiply_opacity(shown);
    words.spacing_mut().item_spacing.y = 2.0;
    widgets::marquee_line(
        &mut words,
        &gettext(locale, "Up next"),
        theme::semibold(12.0),
        Color32::from_white_alpha(170),
        reduced,
    );
    widgets::marquee_line(
        &mut words,
        &entry.name,
        theme::semibold(16.0),
        Color32::WHITE,
        reduced,
    );
    if !entry.subtitle.is_empty() {
        widgets::marquee_line(
            &mut words,
            &entry.subtitle,
            theme::regular(13.0),
            Color32::from_white_alpha(170),
            reduced,
        );
    }
}

/// A frosted card, the Spotify panel's own, holding `add`.
fn panel_card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // Painted after the contents are laid out, under them, with continuous
    // corners ([`super::shape`]).
    let fill = ui.painter().add(egui::Shape::Noop);
    let shown = Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui)
    });
    ui.painter().set(
        fill,
        super::shape::filled(
            shown.response.rect,
            super::INNER_CARD_RADIUS,
            Color32::from_white_alpha(18),
        ),
    );
    shown.inner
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
    // The rows are cloned, so a right-click's menu can take `&mut App`
    // while reading the row.
    let rows: Vec<(usize, crate::api::models::PlayableItem)> = app
        .queue
        .get()
        .map(|queue| {
            queue
                .queue
                .iter()
                .enumerate()
                .take(5)
                .map(|(index, item)| (index, item.clone()))
                .collect()
        })
        .unwrap_or_default();
    if rows.is_empty() {
        return;
    }
    let reduced = app.motion.reduced();
    // The rows borrow the queue, so the clicks are collected and pushed once
    // the card is drawn, not from inside its closure.
    let mut open_queue = false;
    let mut play = None;
    panel_card(ui, |ui| {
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
        if let Some(left) = queue_time_left(app, now) {
            theme::text(
                ui,
                gettext(locale, "{time} left in the queue")
                    .replace("{time}", &crate::util::format_total_ms(locale, left)),
                theme::regular(12.0),
                palette.secondary,
            );
        }
        ui.add_space(8.0);
        let mut glide = glide::Glide::begin(ui, ui.scope_id().with("next-up-glide"), reduced);
        for (slot, (index, item)) in rows.into_iter().enumerate() {
            let height = 48.0;
            let placed = glide.row(item.uri(), slot, height);
            // Placed before drawing, so the row's click target follows the
            // glide as well as its paint.
            glide::Glide::place(ui, Some(&placed), |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
                // The queue's row menu on a right-click, as Up Next's column.
                super::held::Menu::on_dark().show_context(&response, |menu| {
                    widgets::item_menu(
                        menu,
                        app,
                        &item,
                        Some(&crate::model::RowContext::Queue),
                        Some(index),
                    );
                });
                let lit = crate::motion::fade(ui, response.id, response.hovered());
                if lit > 0.0 {
                    ui.painter().rect_filled(
                        rect.expand2(vec2(6.0, 0.0)),
                        super::THUMB_RADIUS,
                        Color32::from_white_alpha((14.0 * lit) as u8),
                    );
                }
                let art = Rect::from_min_size(rect.min + vec2(0.0, 4.0), vec2(40.0, 40.0));
                widgets::paint_cover(
                    ui,
                    palette,
                    app.item_image(&item, 64).as_deref(),
                    art,
                    super::THUMB_RADIUS,
                    Icon::Music,
                    Some(app.backend.art()),
                );
                // A play glyph over the cover while the row is hovered, as
                // the queue's rows show.
                if lit > 0.0 {
                    ui.painter().rect_filled(
                        art,
                        super::THUMB_RADIUS,
                        Color32::from_black_alpha((100.0 * lit) as u8),
                    );
                    theme::paint_icon(
                        ui,
                        Icon::PlayFilled,
                        Rect::from_center_size(art.center(), vec2(20.0, 20.0)),
                        20.0,
                        Color32::WHITE.gamma_multiply(lit),
                    );
                }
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
                words.spacing_mut().interact_size.y = 0.0;
                widgets::marquee_line(
                    &mut words,
                    item.name(),
                    theme::medium(13.5),
                    palette.text,
                    reduced,
                );
                words.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if app.queued_suggestion(item.uri()) {
                        widgets::suggestion_badge(ui, palette, locale, 14.0);
                    }
                    widgets::marquee_line(
                        ui,
                        &item.subtitle(),
                        theme::regular(12.0),
                        palette.secondary,
                        reduced,
                    );
                });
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
                    play = Some((item.uri().to_string(), index as u32));
                }
            });
        }
        glide.end(ui);
    });
    if open_queue {
        app.actions.push(Action::ToggleQueuePanel);
    }
    if let Some((uri, index)) = play {
        app.actions.push(Action::PlayFromRow {
            context: crate::model::RowContext::Queue,
            uri,
            index,
        });
    }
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
    // While the DJ speaks the card keeps what it has and asks for nothing,
    // as Spicy Lyrics does over a voice clip.
    let speaking = app.dj().speaking;
    let picture = app
        .known_artist(&id)
        .or_else(|| app.artist_pages.get(&id).and_then(|page| page.artist.get()))
        .and_then(|artist| crate::api::models::pick_image(&artist.images, 640))
        .map(str::to_owned);
    if !speaking
        && picture.is_none()
        && app
            .artist_pages
            .get(&id)
            .is_none_or(|page| matches!(page.artist, Loadable::NotLoaded))
    {
        app.actions.push(Action::RequestArtist(id.clone()));
    }
    let listeners = app.play_counts.get(&uri).copied();
    if !speaking && listeners.is_none() {
        app.actions.push(Action::RequestPlayCounts(uri.clone()));
    }
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, (width * 0.75).min(300.0) + 64.0),
        Sense::click(),
    );
    let radius = super::INNER_CARD_RADIUS;
    ui.painter().add(super::shape::filled(
        rect,
        radius,
        Color32::from_white_alpha(18),
    ));
    let art = Rect::from_min_size(rect.min, vec2(width, rect.height() - 64.0));
    // The picture is the card's top: rounded where the card is, square where
    // it meets the words, so no notch of the card shows at its foot.
    let mut picture_ui = ui.new_child(UiBuilder::new().max_rect(art));
    picture_ui.set_clip_rect(art.intersect(ui.clip_rect()));
    widgets::paint_cover(
        &picture_ui,
        palette,
        picture.as_deref(),
        art.with_max_y(art.bottom() + radius),
        radius,
        Icon::User,
        Some(app.backend.art()),
    );
    let painter = ui.painter();
    // The heading sits over the picture, as Spotify's does, in a fade cut to
    // the picture's corners.
    top_fade(
        painter,
        Rect::from_min_size(art.min, vec2(art.width(), 64.0)),
        radius,
        Color32::from_black_alpha(140),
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
    art_w: f32,
    art_h: f32,
) {
    let width = ui.available_width();
    let left = ui.cursor().left() + (width - art_w) / 2.0;
    let art = Rect::from_min_size(pos2(left, ui.cursor().top()), vec2(art_w, art_h));
    ui.advance_cursor_after_rect(art);
    let art_url = app.small_art(now, art_w);
    // Spicy's cover gestures: drag sideways to skip, double-tap to play or
    // pause. While dragged the cover follows the pointer, cut off at its
    // place's sides.
    let (cover, swipe, badge, badge_playing, _) =
        cover_gestures(app, ui, art, now.playing, &now.uri);
    let draw = if swipe == 0.0 {
        art
    } else {
        art.translate(vec2(swipe, 0.0))
    };
    let clip = ui.clip_rect();
    if swipe != 0.0 {
        ui.set_clip_rect(Rect::from_min_max(
            pos2(art.left(), art.top() - art.height()),
            pos2(art.right(), art.bottom() + art.height()),
        ));
    }
    cover_change::paint(
        ui,
        palette,
        app.backend.art(),
        cover_change::Cover {
            key: "now-playing-panel",
            track: &now.uri,
            url: art_url,
            direction: cover_change::direction(app.cover_skip, std::time::Instant::now()),
        },
        draw,
        super::INNER_CARD_RADIUS,
    );
    if swipe != 0.0 {
        ui.set_clip_rect(clip);
    }
    cover_badge(ui, art, draw, badge, badge_playing);
    // No play button or other controls over this cover: the player bar
    // already has them (ROADMAP owner decision 2026-12-19). Full screen keeps
    // Spicy's controls on its cover.
    let cover = cover.on_hover_cursor(egui::CursorIcon::PointingHand);
    cover.on_hover_text(cover_hint(app));
    ui.add_space(12.0);
    song_row(app, ui, now, palette);
}

/// The song's title and artists with the save button beside them.
fn song_row(
    app: &mut App,
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    palette: &theme::Palette,
) {
    let song = app.now_playing_item();
    let reduced = app.motion.reduced();
    let suggested = !now.is_episode && app.playing_suggestion(&now.uri);
    let style = SongStyle {
        title: theme::bold(20.0),
        title_color: palette.text,
        by: theme::regular(14.0),
        by_color: palette.secondary,
        reduced,
        suggested: suggested.then_some((*palette, app.locale)),
    };
    let artists_line = byline(app, now);
    let (picked, ()) = egui::Sides::new().shrink_left().spacing(8.0).show(
        ui,
        |ui| {
            let key = ui.scope_id().with("song-row-swap");
            song_swap(
                ui,
                key,
                now,
                &artists_line,
                reduced,
                |ui, title, subtitle, live| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        song_lines(ui, now, title, subtitle, live, &style)
                    })
                    .inner
                },
            )
        },
        |ui| {
            if now.is_episode {
                return;
            }
            if suggested {
                let (rect, _) = ui.allocate_exact_size(vec2(68.0, 34.0), Sense::hover());
                let (dismiss, keep) = rect.split_left_right_at_fraction(0.5);
                let id = egui::Id::unique("now-playing-suggestion");
                widgets::suggestion_buttons(ui, app, palette, &now.uri, id, [dismiss, keep], 22.0);
                return;
            }
            // Spotify's plus: likes the song, then opens the playlists it
            // can go in.
            super::player_bar::save_button(
                app,
                ui,
                palette,
                &now.uri,
                song.as_ref(),
                "now-playing-liked-playlists",
                22.0,
            );
        },
    );
    app.actions.extend(picked);
    // The album under the artist, as a link to its page, when the Album
    // setting asks for it.
    if app.settings.lyrics_now_playing_album == NowPlayingAlbum::UnderArtist
        && !now.album_name.is_empty()
    {
        ui.add_space(2.0);
        if theme::link(
            ui,
            now.album_name.clone(),
            theme::regular(13.0),
            palette.secondary,
        )
        .clicked()
            && let Some(id) = &now.album_id
        {
            app.actions
                .push(Action::Open(crate::model::Page::Album(id.clone())));
        }
    }
}

/// The Lyrics view: the Kawarp background and the words in the
/// middle of the window, the panels left beside it.
pub fn lyrics_page(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(Frame::new().fill(app.palette.window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            // Spotify's layout: the words in a rounded card under the top
            // bar, which spans the window.
            theme::apply_local(ui, &theme::Palette::dark());
            let card = super::page_card(app, rect, ui.cursor().top() + super::CARD_GAP);
            if card.height() < 80.0 {
                return;
            }
            background(
                app,
                &mut ui.new_child(UiBuilder::new().max_rect(card)),
                card,
            );
            let body = card;
            // Spicy Lyrics' page: 18cqw on the left and 15.5cqw on the
            // right, plus the 5cqw every line keeps clear at its end.
            let w = body.width();
            let size = lyric_size(app, w);
            // The Up Next card lifts the bottom fade while it shows.
            let peek = next_up_peek_height(app, ui.ctx());
            let look = stage::Look {
                font: size,
                pad_left: w * 0.18,
                pad_right: w * (0.155 + 0.05),
                line_end_pad: w * 0.05,
                anchor: stage::Anchor::Center {
                    lift: 24.0 * size / 56.0,
                    rest_top: 0.3,
                },
                mask: (16.0, 64.0 + peek),
                foot: 0.0,
                minimal: false,
                wheel: true,
            };
            // The card's own lyrics and Up Next switch: the queue takes the
            // words' place in the card, not the window.
            let queue = ui.ctx().data(|data| {
                data.get_temp::<bool>(egui::Id::unique("lyrics-card-queue"))
                    .unwrap_or(false)
            });
            if queue {
                up_next_page(app, ui, body);
            } else {
                lyrics_view(app, ui, body, "split", look);
                if peek > 0.0 {
                    next_up_peek(app, ui, body, w * 0.18);
                }
            }
            if let Some(show) = card_switch(app, ui, body, queue) {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(egui::Id::unique("lyrics-card-queue"), show));
                if show && matches!(app.queue, Loadable::NotLoaded) {
                    app.actions.push(Action::RefreshQueue);
                }
            }
            let shown = page_pill_shown(ui, body);
            // At the foot, the pill makes way for the switch in the corner.
            let right =
                if app.settings.lyrics_view_controls_position == ViewControlsPosition::Bottom {
                    body.right() - CARD_SWITCH_INSET - card_switch_size().x - 8.0
                } else {
                    body.right() - 20.0
                };
            view_controls(app, ui, body, false, PillAt::Right(right), shown);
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
    // No words while the DJ speaks over the last song (`shown_lyrics`).
    // While they load, their skeleton stands where they will.
    let words = matches!(shown_lyrics(app), Ok(_) | Err(Missing::Loading));
    let queue = app.show_queue_panel;
    // Below 1000 points the two halves are too narrow; compact is the only
    // layout that fits.
    let compact = app.fullscreen_compact || w < 1000.0;
    let (chrome, awake, rise) = idle_chrome(ui);
    // Where the player is this frame, for the next frame's Full state.
    let mut media = Rect::NOTHING;
    if app.fullscreen_nowbar_hidden && !compact {
        words_only_page(app, ui, page, words, queue);
        remember_media(ui, media);
        view_switch(app, ui, page, false, chrome);
        view_controls(app, ui, page, true, PillAt::Center, chrome);
        hide_idle_pointer(ui, page, awake);
        return;
    }
    if compact {
        media = compact_page(app, ui, page, words, queue, chrome);
        remember_media(ui, media);
        // After the page, so the words' click area cannot take the switch.
        view_switch(app, ui, page, false, chrome);
        view_controls(app, ui, page, true, PillAt::Center, chrome);
        hide_idle_pointer(ui, page, awake);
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
        egui::Id::unique("lyrics-canvas-stage"),
        if canvas_cover::ready(app, ui.ctx()) {
            1.0
        } else {
            0.0
        },
        crate::motion::seconds(ui.ctx(), 0.35),
    );
    // The loop runs a little past the middle and dissolves over a long,
    // eased stretch, as Spicy's Canvas Stage mask does, so there is no edge
    // where the picture meets Kawarp.
    let swapped = app.fullscreen_swapped;
    // A click on the Canvas spreads it over the whole screen, the words
    // fading away; another click brings them back. Registered before the
    // dock, so the dock's controls keep their clicks.
    let ready = canvas_cover::ready(app, ui.ctx());
    let track = app.now_playing().map(|now| now.uri).unwrap_or_default();
    let grow = canvas_expansion(
        app.motion.reduced(),
        ui.ctx(),
        fullscreen_canvas_key(),
        ready,
        &track,
    );
    let canvas_hit = (ready && stage > 0.5).then(|| {
        let hit = if grow > 0.0 { page } else { song_half };
        canvas_accessible(
            ui.interact(hit, ui.scope_id().with("fullscreen-canvas"), Sense::click()),
            fullscreen_canvas_key(),
            app.locale,
        )
    });
    let reach = egui::lerp(w * 0.12..=half, grow);
    let stage_rect = if swapped {
        Rect::from_min_max(
            pos2(song_half.left() - reach, rect.top()),
            pos2(song_half.right(), rect.bottom()),
        )
    } else {
        Rect::from_min_max(
            pos2(song_half.left(), rect.top()),
            pos2(song_half.right() + reach, rect.bottom()),
        )
    };
    let shapes = canvas_cover::stage_shapes(app, ui, stage_rect, stage, |x, _| {
        let towards_words = if swapped { 1.0 - x } else { x };
        egui::lerp(stage_mask(towards_words)..=1.0, grow)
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
        // It fades sideways with the loop, so it has no edge of its own.
        const COLUMNS: u32 = 16;
        let mut scrim = egui::Mesh::default();
        for column in 0..=COLUMNS {
            let x = column as f32 / COLUMNS as f32;
            let towards_words = if swapped { 1.0 - x } else { x };
            let dark = Color32::from_black_alpha((160.0 * stage * stage_mask(towards_words)) as u8);
            let px = foot.left() + foot.width() * x;
            scrim.colored_vertex(pos2(px, foot.top()), Color32::TRANSPARENT);
            scrim.colored_vertex(pos2(px, foot.bottom()), dark);
            if column > 0 {
                let at = column * 2;
                scrim.add_triangle(at - 2, at, at - 1);
                scrim.add_triangle(at, at + 1, at - 1);
            }
        }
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
        let outside = app.settings.lyrics_timeline_outside_cover;
        dock(
            app,
            &mut dock_ui,
            dock_rect,
            swapped,
            chrome,
            Some(rise),
            outside,
        );
        media = media.union(dock_rect);
    }
    // The pill lines up with the player: the dock over a Canvas, the cover
    // without one.
    let mut pill_edge = if swapped {
        song_half.right() - inset
    } else {
        song_half.left() + inset
    };
    if stage < 1.0 {
        // The cover, out towards the screen's edge, with the song under it;
        // hovering the cover shows its controls, so the cover is the player.
        // Spicy's Timeline Outside Media Box puts the progress bar between
        // the cover and the song, always in view, instead of on the cover.
        let outside = app.settings.lyrics_timeline_outside_cover;
        // Room kept for the progress bar under the cover when it is there.
        let room = if outside { 48.0 } else { 0.0 };
        let bar = (song_half.width() * 0.62)
            .min(h - DOCK_HEAD - 120.0 - room)
            .max(160.0);
        let timeline_h = if outside {
            header_timeline_height(bar)
        } else {
            24.0
        };
        let block = bar + timeline_h + DOCK_HEAD;
        let art_left = if swapped {
            song_half.right() - inset * 2.0 - bar
        } else {
            song_half.left() + inset * 2.0
        };
        let art = Rect::from_min_size(
            pos2(art_left, page.top() + ((h - block) / 2.0).max(56.0)),
            vec2(bar, bar),
        );
        if stage < 0.5 {
            pill_edge = if swapped { art.right() } else { art.left() };
        }
        let mut still = ui.new_child(UiBuilder::new().max_rect(page));
        still.multiply_opacity(1.0 - stage);
        cover(app, &mut still, art, 0.025, false);
        cover_controls(app, &mut still, art, !outside);
        let timeline = Rect::from_min_size(pos2(art.left(), art.bottom()), vec2(bar, timeline_h));
        if outside {
            header_timeline(app, &mut still, timeline);
        }
        let title = Rect::from_min_size(pos2(art.left(), timeline.bottom()), vec2(bar, DOCK_HEAD));
        let mut title_ui = still.new_child(UiBuilder::new().max_rect(title));
        // The title alone: the controls live on the cover.
        dock(app, &mut title_ui, title, false, 0.0, None, false);
        media = media.union(art).union(timeline).union(title);
    }
    remember_media(ui, media);
    // The words' half: the lyrics, or the queue in their place, crossfaded.
    let (to_queue, from_lyrics) = view_swap(ui, queue);
    // Expanded, the Canvas has the screen: the words' half fades away.
    let (to_queue, from_lyrics) = (to_queue * (1.0 - grow), from_lyrics * (1.0 - grow));
    if to_queue > 0.0 {
        let mut up = swap_layer(ui, words_half, to_queue);
        up_next_page(app, &mut up, swap_rect(words_half, to_queue));
    }
    if from_lyrics <= 0.0 {
    } else if words {
        let mut ui = swap_layer(ui, words_half, from_lyrics);
        let ui = &mut ui;
        let font = lyric_size(app, half);
        let (pad_left, pad_right) = if swapped {
            (inset * 1.5, 24.0)
        } else {
            (24.0, inset * 1.5)
        };
        // The Up Next card lifts the bottom fade while it shows.
        let peek = next_up_peek_height(app, ui.ctx());
        let look = stage::Look {
            font,
            pad_left,
            pad_right,
            line_end_pad: 0.0,
            anchor: stage::Anchor::Center {
                lift: 30.0 * font / 56.0,
                rest_top: 0.25,
            },
            mask: (16.0, 64.0 + peek),
            foot: 0.0,
            minimal: true,
            wheel: true,
        };
        lyrics_view(app, ui, words_half, "fullscreen", look);
        if peek > 0.0 {
            next_up_peek(app, ui, words_half, pad_left);
        }
    } else {
        let note_rect = Rect::from_center_size(words_half.center(), vec2(360.0, 160.0));
        let mut note = swap_layer(ui, words_half, from_lyrics).new_child(
            UiBuilder::new()
                .max_rect(note_rect)
                .layout(Layout::top_down(Align::Center)),
        );
        match shown_lyrics(app) {
            Ok(_) | Err(Missing::Nothing) => {}
            Err(why) if notice_hidden(app, &why) => {}
            Err(why) => missing(app, &mut note, why),
        }
    }
    // While the words fade the Canvas is what the pointer is over: a click
    // there turns it back, instead of reaching the fading lines or queue.
    if let Some(canvas_hit) = &canvas_hit {
        let words_hit = (grow > 0.0).then(|| {
            canvas_accessible(
                ui.interact(
                    words_half,
                    ui.scope_id().with("fullscreen-canvas-over-words"),
                    Sense::click(),
                ),
                fullscreen_canvas_key(),
                app.locale,
            )
        });
        let hits: Vec<&egui::Response> = std::iter::once(canvas_hit)
            .chain(words_hit.as_ref())
            .collect();
        canvas_click(&mut app.actions, &hits, fullscreen_canvas_key());
        for hit in hits {
            canvas_focus(hit);
        }
    }
    // After the lyrics, so their click area cannot take the buttons. Over
    // the song's half, in line with the player, as in Spicy's Canvas Stage.
    let pill_at = if swapped {
        PillAt::Right(pill_edge)
    } else {
        PillAt::Left(pill_edge)
    };
    // Spicy's lyrics and queue switch, at the far corner from the song,
    // after the words so their click area cannot take it.
    view_switch(app, ui, page, swapped, chrome);
    view_controls(app, ui, page, true, pill_at, chrome);
    hide_idle_pointer(ui, page, awake);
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
    let (to_queue, from_lyrics) = view_swap(ui, queue);
    if to_queue > 0.0 {
        let mut up = swap_layer(ui, body, to_queue);
        up_next_page(app, &mut up, swap_rect(body, to_queue));
    }
    let mut ui = swap_layer(ui, page, from_lyrics);
    let ui = &mut ui;
    if from_lyrics <= 0.0 {
    } else if words {
        let font = lyric_size(app, w * 0.7);
        // The Up Next card lifts the bottom fade while it shows.
        let peek = next_up_peek_height(app, ui.ctx());
        let look = stage::Look {
            font,
            pad_left: 0.0,
            pad_right: 0.0,
            line_end_pad: 0.0,
            anchor: stage::Anchor::Center {
                lift: 30.0 * font / 56.0,
                rest_top: 0.25,
            },
            mask: (16.0, 64.0 + peek),
            foot: 0.0,
            minimal: true,
            wheel: true,
        };
        lyrics_view(app, ui, body, "fullscreen", look);
        if peek > 0.0 {
            next_up_peek(app, ui, body, 0.0);
        }
    } else {
        let mut note = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_center_size(page.center(), vec2(360.0, 160.0)))
                .layout(Layout::top_down(Align::Center)),
        );
        match shown_lyrics(app) {
            Ok(_) | Err(Missing::Nothing) => {}
            Err(why) if notice_hidden(app, &why) => {}
            Err(why) => missing(app, &mut note, why),
        }
    }
}

/// Full screen's compact layout, Spicy's Compact Mode: a cover with the
/// song beside it at the top, the words under them, and the player along
/// the foot.
fn compact_page(
    app: &mut App,
    ui: &mut egui::Ui,
    page: Rect,
    words: bool,
    queue: bool,
    chrome: f32,
) -> Rect {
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
    let picked = song_text(app, ui, text, size, size * 0.6, Align::Min, true);
    app.actions.extend(picked);
    // Clear of the lyrics and Up Next switch in the corner.
    let dock_w = (w - inset * 2.0 - 140.0).clamp(280.0, 620.0);
    let dock_rect = Rect::from_min_max(
        pos2(page.left() + inset, page.bottom() - 24.0 - DOCK_CONTROLS),
        pos2(page.left() + inset + dock_w, page.bottom() - 24.0),
    );
    if chrome > 0.01 {
        let mut dock_ui = ui.new_child(UiBuilder::new().max_rect(dock_rect));
        dock_ui.multiply_opacity(chrome);
        dock_controls(app, &mut dock_ui, dock_rect);
    }
    let body = Rect::from_min_max(
        pos2(page.left(), art.bottom() + 12.0),
        pos2(page.right(), dock_rect.top() - 12.0),
    );
    let (to_queue, from_lyrics) = view_swap(ui, queue);
    if to_queue > 0.0 {
        let mut up = swap_layer(ui, body, to_queue);
        up_next_page(app, &mut up, swap_rect(body, to_queue));
    }
    let mut ui = swap_layer(ui, page, from_lyrics);
    let ui = &mut ui;
    if from_lyrics <= 0.0 {
    } else if words {
        let font = lyric_size(app, w);
        let look = stage::Look {
            font,
            pad_left: inset,
            pad_right: inset,
            line_end_pad: 0.0,
            anchor: stage::Anchor::Top(font * 1.4),
            mask: (16.0, 64.0),
            foot: 0.0,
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
            Err(why) if notice_hidden(app, &why) => {}
            Err(why) => missing(app, &mut note, why),
        }
    }
    // The player: the cover, the song and its controls.
    art.union(text).union(dock_rect)
}

/// How long full screen's controls stay after the pointer stops, Spicy's
/// `Fullscreen.ts`.
const IDLE_S: f64 = 0.75;

/// Full screen's controls dimmed while the pointer is over the words rather
/// than the player, Spicy's `Dim` state.
const CHROME_DIM: f32 = 0.65;

fn media_id() -> egui::Id {
    egui::Id::unique("fullscreen-media")
}

fn chrome_rects_id() -> egui::Id {
    egui::Id::unique("fullscreen-chrome-rects")
}

/// Notes a full-screen control (the pill, the lyrics and Up Next switch)
/// drawn this frame, so a pointer resting on it next frame holds the
/// controls up (ROADMAP 7.5: never hide what the mouse is on).
fn remember_chrome(ui: &egui::Ui, rect: Rect) {
    ui.ctx().data_mut(|data| {
        let rects = data.get_temp_mut_or_default::<Vec<Rect>>(chrome_rects_id());
        if rects.len() < 8 {
            rects.push(rect);
        }
    });
}

/// Where full screen's player (the cover, the song and its controls) was
/// drawn this frame, for the next frame's [`idle_chrome`].
fn remember_media(ui: &egui::Ui, media: Rect) {
    ui.ctx()
        .data_mut(|data| data.insert_temp(media_id(), media));
}

/// Spicy's full screen states (ROADMAP 6.2): Hidden, Dim while the pointer
/// moves over the page, Full over the player or while a button or slider is
/// held. The pill, the player's controls and the lyrics and Up Next switch
/// come in as the pointer moves and go [`IDLE_S`] after it stops, unless it
/// rests on the player. Returns their opacity, whether they are wanted,
/// and how far they have come in, 0..1, apart from the dimming.
fn idle_chrome(ui: &egui::Ui) -> (f32, bool, f32) {
    let ctx = ui.ctx();
    let id = egui::Id::unique("fullscreen-idle-chrome");
    let (now, moved, held, gone) = ui.input(|input| {
        (
            input.time,
            input.pointer.delta() != egui::Vec2::ZERO
                || input.pointer.any_pressed()
                || input
                    .raw
                    .events
                    .iter()
                    .any(|event| matches!(event, egui::Event::MouseWheel { .. })),
            input.pointer.any_down(),
            input
                .raw
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::PointerGone)),
        )
    });
    let last = match ctx.data(|data| data.get_temp::<f64>(id)) {
        // The pointer left the window: the controls go at once.
        _ if gone && !held => {
            ctx.data_mut(|data| data.insert_temp(id, f64::NEG_INFINITY));
            f64::NEG_INFINITY
        }
        // Full screen opens with its controls showing, then lets them go.
        Some(last) if !moved && !held => last,
        _ => {
            ctx.data_mut(|data| data.insert_temp(id, now));
            now
        }
    };
    let idle = now - last;
    let media = ctx
        .data(|data| data.get_temp::<Rect>(media_id()))
        .unwrap_or(Rect::NOTHING);
    // Last frame's controls; this frame's note themselves as they draw.
    let controls = ctx.data_mut(|data| {
        std::mem::take(data.get_temp_mut_or_default::<Vec<Rect>>(chrome_rects_id()))
    });
    let pointer = ui
        .input(|input| input.pointer.hover_pos())
        .filter(|_| !gone);
    let over_media = pointer.is_some_and(|at| media.contains(at));
    let over_control = pointer.is_some_and(|at| controls.iter().any(|rect| rect.contains(at)));
    // A menu open from the pill, such as the lyrics settings, holds too.
    let full = held || over_media || over_control || egui::Popup::is_any_open(ctx);
    let awake = full || idle < IDLE_S;
    if awake && !full {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((IDLE_S - idle).max(0.0)));
    }
    // In quickly, out a little slower, as Spicy's controls spring.
    let shown = ctx.animate_value_with_time(
        id.with("shown"),
        if awake { 1.0 } else { 0.0 },
        crate::motion::seconds(ctx, if awake { 0.18 } else { 0.32 }),
    );
    let level = ctx.animate_value_with_time(
        id.with("level"),
        chrome_level(full),
        crate::motion::seconds(ctx, 0.2),
    );
    (shown * level, awake, shown)
}

/// How strongly the awake controls show: whole over the player or while
/// held, dimmed otherwise.
fn chrome_level(full: bool) -> f32 {
    if full { 1.0 } else { CHROME_DIM }
}

/// Hides the pointer over full screen once the controls have gone, as video
/// players do; the next move brings both back.
fn hide_idle_pointer(ui: &egui::Ui, page: Rect, awake: bool) {
    if !awake && ui.rect_contains_pointer(page) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::None);
    }
}

/// The Canvas Stage's fade towards the words, 0 at the song's side and 1
/// past the middle: an eased fall that starts early and lands softly, so
/// the loop melts into Kawarp instead of stopping at a line.
fn stage_mask(towards_words: f32) -> f32 {
    let t = canvas_cover::smoothstep(0.3, 1.0, towards_words);
    // Squared, so the last stretch is nearly clear before the edge.
    let left = 1.0 - t;
    left * left
}

/// How far full screen has turned from the words to Up Next: the words go
/// first and the queue follows, overlapping in the middle.
fn view_swap(ui: &egui::Ui, queue: bool) -> (f32, f32) {
    let t = ui.ctx().animate_value_with_time(
        egui::Id::unique("fullscreen-view-swap"),
        if queue { 1.0 } else { 0.0 },
        crate::motion::seconds(ui.ctx(), 0.45),
    );
    (
        canvas_cover::smoothstep(0.3, 1.0, t),
        1.0 - canvas_cover::smoothstep(0.0, 0.7, t),
    )
}

/// A layer of the words' side at `shown` opacity.
fn swap_layer(ui: &mut egui::Ui, rect: Rect, shown: f32) -> egui::Ui {
    let mut layer = ui.new_child(UiBuilder::new().max_rect(rect));
    layer.multiply_opacity(shown.clamp(0.0, 1.0));
    layer
}

/// Up Next rises into place as it comes in.
fn swap_rect(rect: Rect, shown: f32) -> Rect {
    let ease = 1.0 - (1.0 - shown.clamp(0.0, 1.0)).powi(3);
    rect.translate(vec2(0.0, (1.0 - ease) * 36.0))
}

/// Where full screen's view pill sits along the top.
#[derive(Clone, Copy)]
enum PillAt {
    Center,
    /// Its left edge at this x.
    Left(f32),
    /// Its right edge at this x.
    Right(f32),
}

/// The view buttons in Spicy's frosted pill. In full screen, at the top on
/// the words' side: compact mode, swap sides, the system's own full screen,
/// settings and leave; in the Lyrics view, at the top right: settings, full
/// screen and close.
fn view_controls(
    app: &mut App,
    ui: &mut egui::Ui,
    page: Rect,
    fullscreen: bool,
    at: PillAt,
    shown: f32,
) {
    // Full screen's idle pill goes; the Lyrics page's stays as hit targets
    // while unseen, so moving onto a button brings it back.
    if fullscreen && shown <= 0.01 {
        return;
    }
    let mut faded = ui.new_child(UiBuilder::new().max_rect(page));
    faded.multiply_opacity(shown);
    let ui = &mut faded;
    let locale = app.locale;
    let compact = app.fullscreen_compact || page.width() < 1000.0;
    // Cow keeps the English source borrowed: no String per button per frame.
    let mut buttons: Vec<(Icon, std::borrow::Cow<'static, str>, Action, bool)> = Vec::new();
    if fullscreen {
        // Spicy's order: compact mode, the NowBar, swap sides, full screen.
        buttons.push((
            Icon::LayoutPanelTop,
            if compact {
                gettext(locale, "Disable compact mode")
            } else {
                gettext(locale, "Compact mode")
            },
            Action::ToggleFullscreenCompact,
            app.fullscreen_compact,
        ));
        if !compact {
            buttons.push((
                Icon::PanelLeft,
                gettext(locale, "NowBar"),
                Action::ToggleFullscreenNowBar,
                !app.fullscreen_nowbar_hidden,
            ));
        }
        if !compact && !app.fullscreen_nowbar_hidden {
            buttons.push((
                Icon::ArrowLeftRight,
                gettext(locale, "Swap NowBar side"),
                Action::SwapFullscreenSides,
                false,
            ));
        }
        let native = ui.input(|input| input.viewport().fullscreen.unwrap_or(false));
        buttons.push((
            Icon::MaximizeScreen,
            if native {
                gettext(locale, "Leave system full screen")
            } else {
                gettext(locale, "System full screen")
            },
            Action::ToggleNativeFullscreen,
            native,
        ));
    }
    // Beside the settings, where there are words to translate.
    if let crate::model::Loadable::Loaded(Some(lyrics)) = &app.lyrics
        && !lyrics.instrumental
        && !app.dj().speaking
    {
        let on = app.settings.lyrics_translate;
        buttons.push((
            Icon::Languages,
            if on {
                gettext(locale, "Show the original words only")
            } else {
                gettext(locale, "Translate lyrics")
            },
            Action::TranslateLyrics(!on),
            on,
        ));
    }
    let count = buttons.len() as f32 + if fullscreen { 2.0 } else { 3.0 };
    let size = vec2(
        count * PILL_BUTTON + (count - 1.0) * 4.0 + 10.0,
        PILL_BUTTON + 10.0,
    );
    // Spicy fades the pill's opacity only, with no drop. The Lyrics view's
    // sits at the top or, with View controls position on Bottom, level with
    // the lyrics and Up Next switch at the foot, as Spicy's 24 px from
    // either edge.
    let top = if fullscreen {
        page.top() + 16.0
    } else if app.settings.lyrics_view_controls_position == ViewControlsPosition::Bottom {
        page.bottom() - CARD_SWITCH_INSET - size.y
    } else {
        page.top() + 12.0
    };
    let left = match at {
        PillAt::Center => page.center().x - size.x / 2.0,
        PillAt::Left(x) => x,
        PillAt::Right(x) => x - size.x,
    };
    let pill = Rect::from_min_size(pos2(left, top), size);
    if fullscreen {
        remember_chrome(ui, pill);
    }
    // The Lyrics page keeps the buttons as hit targets while the pill is
    // unseen; skip the frost then, or every frame still copies and blurs.
    if shown > 0.01 {
        frosted_pill(app, ui, pill);
    }
    let mut row = ui.new_child(
        UiBuilder::new()
            .max_rect(pill.shrink(5.0))
            .layout(Layout::left_to_right(Align::Center)),
    );
    row.spacing_mut().item_spacing.x = 4.0;
    let mut focused = false;
    for (icon, tip, action, on) in buttons {
        let response = pill_control(&mut row, icon, &tip, on);
        focused |= response.has_focus();
        if response.clicked() {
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
    focused |=
        settings.has_focus() || egui::Popup::is_id_open(row.ctx(), settings.id.with("quick"));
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
        let expand = pill_control(
            &mut row,
            Icon::Expand,
            &gettext(locale, "Full screen lyrics"),
            false,
        );
        if expand.clicked() {
            app.actions.push(Action::SetLyricsFullscreen(true));
        }
        let close = pill_control(&mut row, Icon::X, &gettext(locale, "Close"), false);
        if close.clicked() {
            app.actions.push(Action::ToggleLyricsPanel);
        }
        // Its own buttons with focus, or its menu open, keep it whole.
        let held = focused || expand.has_focus() || close.has_focus();
        row.ctx()
            .data_mut(|data| data.insert_temp(page_pill_id(), (pill, held)));
    }
}

fn page_pill_id() -> egui::Id {
    egui::Id::unique("lyrics-page-pill")
}

/// How much of the Lyrics page's view pill shows, as Spicy's page does
/// (ROADMAP 6.2): none at rest, 0.7 while the pointer is over the words,
/// whole over the pill, while one of its buttons has focus or its menu is
/// open. Opacity only, over 0.3 s. Reads where the pill was last frame.
fn page_pill_shown(ui: &egui::Ui, body: Rect) -> f32 {
    let (pill, held) = ui
        .ctx()
        .data(|data| data.get_temp::<(Rect, bool)>(page_pill_id()))
        .unwrap_or((Rect::NOTHING, false));
    let target = page_pill_target(ui.ctx().pointer_hover_pos(), body, pill, held);
    ui.ctx().animate_value_with_time(
        page_pill_id().with("shown"),
        target,
        crate::motion::seconds(ui.ctx(), 0.3),
    )
}

fn page_pill_target(pointer: Option<egui::Pos2>, body: Rect, pill: Rect, held: bool) -> f32 {
    if held || pointer.is_some_and(|at| pill.contains(at)) {
        1.0
    } else if pointer.is_some_and(|at| body.contains(at)) {
        0.7
    } else {
        0.0
    }
}

/// Spicy's switch between the lyrics and Up Next, a frosted pill at the
/// bottom corner of the words' side with the shown one lit.
fn view_switch(app: &mut App, ui: &mut egui::Ui, page: Rect, left: bool, shown: f32) {
    if shown <= 0.01 {
        return;
    }
    let mut faded = ui.new_child(UiBuilder::new().max_rect(page));
    faded.multiply_opacity(shown);
    let ui = &mut faded;
    let size = vec2(2.0 * PILL_BUTTON + 4.0 + 10.0, PILL_BUTTON + 10.0);
    // It rises a little as it fades in.
    let bottom = page.bottom() - 24.0 + (1.0 - shown) * 6.0;
    let pill = if left {
        Rect::from_min_size(pos2(page.left() + 24.0, bottom - size.y), size)
    } else {
        Rect::from_min_size(pos2(page.right() - 24.0 - size.x, bottom - size.y), size)
    };
    // Hidden, it holds nothing: a pointer resting where it was must not
    // bring the controls back.
    if shown > 0.01 {
        remember_chrome(ui, pill);
    }
    if let Some(queue) = switch_pill(app, ui, pill, app.show_queue_panel, "view-switch")
        && queue != app.show_queue_panel
    {
        app.actions.push(Action::ToggleQueuePanel);
    }
}

/// The side of a pill button, Spicy's `--ViewControlSize`.
const PILL_BUTTON: f32 = 34.0;

/// Spicy's frosted capsule behind a row of view buttons.
fn frosted_pill(app: &App, ui: &egui::Ui, pill: Rect) {
    glass::paint(
        ui.painter(),
        pill,
        pill.height() / 2.0,
        &glass::CAPSULE,
        app.settings.lyrics_low_performance,
    );
}

/// The lyrics and Up Next switch in `pill`: a white knob slides to the shown
/// one, its icon knocked out in black. Returns the view clicked, if any.
fn switch_pill(app: &App, ui: &mut egui::Ui, pill: Rect, queue: bool, key: &str) -> Option<bool> {
    let locale = app.locale;
    frosted_pill(app, ui, pill);
    let slot = |index: usize| {
        Rect::from_min_size(
            pill.min + vec2(5.0 + index as f32 * (PILL_BUTTON + 4.0), 5.0),
            vec2(PILL_BUTTON, PILL_BUTTON),
        )
    };
    // The knob glides between the two with a little overshoot.
    let at = ui.ctx().animate_value_with_time(
        egui::Id::unique((key, "knob")),
        if queue { 1.0 } else { 0.0 },
        crate::motion::seconds(ui.ctx(), 0.32),
    );
    let eased = back_out(at);
    let knob = slot(0).center().lerp(slot(1).center(), eased);
    ui.painter()
        .circle_filled(knob, PILL_BUTTON / 2.0, Color32::from_white_alpha(235));
    let mut chosen = None;
    for (index, (icon, tip)) in [
        (Icon::Mic, gettext(locale, "Lyrics")),
        (Icon::ListVideo, gettext(locale, "Up next")),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = slot(index);
        let lit = (index == 1) == queue;
        let response = ui
            .interact(rect, switch_button_id(ui, key, index), Sense::click())
            .on_hover_text(tip.as_ref())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::Button, true, lit, tip.as_ref())
        });
        let hover = ui.ctx().animate_bool_with_time(
            response.id,
            response.hovered() && !lit,
            crate::motion::seconds(ui.ctx(), 0.12),
        );
        if hover > 0.0 {
            ui.painter().circle_filled(
                rect.center(),
                PILL_BUTTON / 2.0,
                Color32::from_white_alpha((30.0 * hover) as u8),
            );
        }
        // Black where the knob covers the icon, white elsewhere.
        let cover = (1.0 - (knob.x - rect.center().x).abs() / (PILL_BUTTON + 4.0)).clamp(0.0, 1.0);
        let color = Color32::WHITE.lerp_to_gamma(Color32::BLACK, cover);
        let press = if response.is_pointer_button_down_on() {
            0.9
        } else {
            1.0
        };
        theme::paint_icon(ui, icon, rect, 17.0 * press, color);
        if response.clicked() && !lit {
            chosen = Some(index == 1);
        }
    }
    chosen
}

/// The id of one of [`switch_pill`]'s two buttons.
fn switch_button_id(ui: &egui::Ui, key: &str, index: usize) -> egui::Id {
    ui.scope_id().with((key, index))
}

/// An ease that runs a touch past 1 and settles back, for the switch knob.
fn back_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    let c = 1.4;
    1.0 + (c + 1.0) * t * t * t + c * t * t
}

/// The Lyrics view's switch between the words and Up Next; returns the
/// view chosen this frame, if any.
fn card_switch(app: &App, ui: &mut egui::Ui, card: Rect, queue: bool) -> Option<bool> {
    let size = card_switch_size();
    let pill = Rect::from_min_size(
        card.max - size - vec2(CARD_SWITCH_INSET, CARD_SWITCH_INSET),
        size,
    );
    let key = "card-switch";
    let buttons = [0, 1].map(|index| switch_button_id(ui, key, index));
    let focused = ui.memory(|memory| buttons.iter().any(|id| memory.has_focus(*id)));
    let shown = ui.ctx().animate_value_with_time(
        egui::Id::unique((key, "shown")),
        card_switch_target(ui.ctx().pointer_hover_pos(), pill, focused),
        crate::motion::seconds(ui.ctx(), 0.3),
    );
    // Only the paint dims: the buttons stay click and focus targets.
    let opacity = ui.opacity();
    ui.multiply_opacity(shown);
    let chosen = switch_pill(app, ui, pill, queue, key);
    ui.set_opacity(opacity);
    chosen
}

/// How strongly the Lyrics view's switch shows, as Spicy's does
/// (`QueueView.css`): 0.65 at rest, whole under the pointer or while one of
/// its buttons has focus.
fn card_switch_target(pointer: Option<egui::Pos2>, pill: Rect, focused: bool) -> f32 {
    if focused || pointer.is_some_and(|at| pill.contains(at)) {
        1.0
    } else {
        0.65
    }
}

/// How far the Lyrics view's switch sits in from the card's corner.
const CARD_SWITCH_INSET: f32 = 20.0;

/// The lyrics and Up Next switch's size: two buttons in a pill.
fn card_switch_size() -> egui::Vec2 {
    vec2(2.0 * PILL_BUTTON + 4.0 + 10.0, PILL_BUTTON + 10.0)
}

/// Spicy's Up Next page in full screen: big rows of what plays next.
fn up_next_page(app: &mut App, ui: &mut egui::Ui, page: Rect) {
    let reduced = app.motion.reduced();
    let palette = theme::Palette::dark();
    let locale = app.locale;
    let inset = (page.width() * 0.07).clamp(24.0, 120.0);
    let column = Rect::from_min_max(
        pos2(page.left() + inset, page.top() + 84.0),
        pos2(page.right() - inset, page.bottom() - 90.0),
    );
    let title = (page.width() * 0.05).clamp(28.0, 44.0);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(column));
    // As the queue panel's heading, name the context the songs come from.
    let heading = match app.playing_from() {
        Some(from) => gettext(locale, "Next from {context}").replace("{context}", &from.name),
        None => gettext(locale, "Up next").into_owned(),
    };
    theme::text(&mut ui, heading, theme::bold(title), Color32::WHITE);
    let mut now_owned = None;
    let Some(now) = app.frame_now_or_owned(&mut now_owned) else {
        return;
    };
    if let Some(left) = queue_time_left(app, now) {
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
    let counts = app
        .queue
        .get()
        .map(|queue| super::queue::glide_counts(&queue.queue))
        .unwrap_or_default();
    if counts.is_empty() {
        if matches!(app.queue, Loadable::NotLoaded) {
            app.actions.push(Action::RefreshQueue);
        }
        theme::text(
            &mut ui,
            if app.dj().session {
                gettext(locale, "The DJ picks what plays next")
            } else {
                gettext(locale, "Nothing queued")
            },
            theme::medium(17.0),
            Color32::from_white_alpha(170),
        );
        return;
    }
    ui.spacing_mut().scroll.fade.strength = 0.0;
    // A click is pushed after the list, once the rows' borrows are done.
    let mut play = None;
    egui::ScrollArea::vertical()
        .id_salt("up-next-page")
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
            let mut glide = glide::Glide::begin(ui, ui.scope_id().with("up-next-glide"), reduced);
            let gap = 6.0 + ui.spacing().item_spacing.y;
            let height = 72.0 + gap;
            widgets::virtual_rows(ui, counts.len(), height, |ui, index| {
                // The rows are cloned, so a right-click's menu can take `&mut App`
                // while reading the row.
                let Some(item) = app
                    .queue
                    .get()
                    .and_then(|queue| queue.queue.get(index))
                    .cloned()
                else {
                    return;
                };
                // 72 points a row and 6 between.
                let placed = glide.row_at(item.uri(), counts[index], index, height);
                // Placed before drawing, so the row's click target follows the
                // glide as well as its paint.
                glide::Glide::place(ui, Some(&placed), |ui| {
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
                    // The queue's row menu on a right-click: play next, add,
                    // remove from queue, save, and the rest.
                    super::held::Menu::on_dark().show_context(&response, |menu| {
                        widgets::item_menu(
                            menu,
                            app,
                            &item,
                            Some(&crate::model::RowContext::Queue),
                            Some(index),
                        );
                    });
                    let lit = ui.ctx().animate_bool_with_time(
                        response.id,
                        response.hovered(),
                        crate::motion::seconds(ui.ctx(), 0.12),
                    );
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
                    // A play glyph over the cover while the row is hovered,
                    // as the queue's rows show.
                    if lit > 0.0 {
                        ui.painter().rect_filled(
                            art,
                            8.0,
                            Color32::from_black_alpha((100.0 * lit) as u8),
                        );
                        theme::paint_icon(
                            ui,
                            Icon::PlayFilled,
                            Rect::from_center_size(art.center(), vec2(26.0, 26.0)),
                            26.0,
                            Color32::WHITE,
                        );
                    }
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
                    words.spacing_mut().interact_size.y = 0.0;
                    widgets::marquee_line(
                        &mut words,
                        item.name(),
                        theme::semibold(19.0),
                        Color32::WHITE,
                        reduced,
                    );
                    words.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 7.0;
                        if app.queued_suggestion(item.uri()) {
                            widgets::suggestion_badge(ui, &palette, locale, 16.0);
                        }
                        widgets::marquee_line(
                            ui,
                            &item.subtitle(),
                            theme::regular(15.0),
                            Color32::from_white_alpha(170),
                            reduced,
                        );
                    });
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
                        play = Some((item.uri().to_string(), index as u32));
                    }
                });
                ui.add_space(gap);
            });
            glide.end(ui);
        });
    if let Some((uri, index)) = play {
        app.actions.push(Action::PlayFromRow {
            context: crate::model::RowContext::Queue,
            uri,
            index,
        });
    }
}

/// A borderless round button in the full-screen pill, lit while hovered.
/// A view control held down eases to 95% over 140 ms on Spicy's ease-out,
/// and back as it is let go (`GroupedViewControls.css`).
const PILL_PRESSED: f32 = 0.95;
const PILL_PRESS_S: f32 = 0.14;
const PILL_PRESS_EASE: motion::Bezier = motion::Bezier(0.23, 1.0, 0.32, 1.0);

/// A view control's scale, `held` 0..1 of the way into its press.
fn pill_scale(held: f32) -> f32 {
    1.0 - (1.0 - PILL_PRESSED) * PILL_PRESS_EASE.ease(held)
}

fn pill_control(ui: &mut egui::Ui, icon: Icon, tooltip: &str, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(PILL_BUTTON, PILL_BUTTON), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tooltip));
    let lit = ui.ctx().animate_bool_with_time(
        response.id,
        response.hovered(),
        crate::motion::seconds(ui.ctx(), 0.12),
    );
    let pressed = ui.ctx().animate_bool_with_time(
        response.id.with("on"),
        on,
        crate::motion::seconds(ui.ctx(), 0.2),
    );
    // Reduced motion keeps the control still, as Spicy's does.
    let down = response.is_pointer_button_down_on() && !crate::motion::reduced(ui.ctx());
    let held = ui
        .ctx()
        .animate_bool_with_time(response.id.with("press"), down, PILL_PRESS_S);
    let scale = pill_scale(held);
    let radius = PILL_BUTTON / 2.0 * scale;
    if lit > 0.0 && pressed < 1.0 {
        ui.painter().circle_filled(
            rect.center(),
            radius,
            Color32::from_white_alpha((30.0 * lit * (1.0 - pressed)) as u8),
        );
    }
    if pressed > 0.0 {
        ui.painter().circle_filled(
            rect.center(),
            radius * (0.7 + 0.3 * pressed),
            Color32::from_white_alpha((235.0 * pressed) as u8),
        );
    }
    let color = Color32::WHITE.lerp_to_gamma(Color32::BLACK, pressed);
    let (turn, shift) = pill_nudge(ui, &response, icon);
    let size = 16.0 * scale;
    if turn == 0.0 && shift == egui::Vec2::ZERO {
        theme::paint_icon(ui, icon, rect, size, color);
    } else {
        let glyph = Rect::from_center_size(rect.center() + shift, vec2(size, size));
        icon.image(color, size)
            .rotate(turn, vec2(0.5, 0.5))
            .paint_at(ui, glyph);
    }
    response
        .on_hover_text(tooltip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Spicy's hover nudges for its view controls (`default.css`): the gear
/// turns 45° and the swap arrows lean a point, over 0.3 s and 0.2 s on its
/// ease-out. Returns the turn in radians and the shift in points. Reduced
/// motion keeps the glyph still.
fn pill_nudge(ui: &egui::Ui, response: &egui::Response, icon: Icon) -> (f32, egui::Vec2) {
    if crate::motion::reduced(ui.ctx()) || !matches!(icon, Icon::Settings | Icon::ArrowLeftRight) {
        return (0.0, egui::Vec2::ZERO);
    }
    let ease = |x: f32| PILL_PRESS_EASE.ease(x);
    let hovered = response.hovered();
    match icon {
        Icon::Settings => {
            let t = ui.ctx().animate_bool_with_time_and_easing(
                response.id.with("nudge"),
                hovered,
                0.3,
                ease,
            );
            (std::f32::consts::FRAC_PI_4 * t, egui::Vec2::ZERO)
        }
        _ => {
            let t = ui.ctx().animate_bool_with_time_and_easing(
                response.id.with("nudge"),
                hovered,
                0.2,
                ease,
            );
            (0.0, vec2(t, 0.0))
        }
    }
}

/// The player's controls under the song: the progress bar and its times,
/// then the save heart, the transport and the volume.
const DOCK_CONTROLS: f32 = 92.0;
/// The progress bar and its times, at the top of the controls.
const DOCK_TIMELINE: f32 = 38.0;
/// The title and artists above the controls.
const DOCK_HEAD: f32 = 60.0;
/// The whole dock: the title and artists, then the controls.
const DOCK_HEIGHT: f32 = DOCK_HEAD + DOCK_CONTROLS;

/// Full screen's player, Spicy's NowBar: the title and artists, then the
/// controls, which fade with `chrome`. With `lift` the title settles into
/// the controls' place while they are away and rises again when they come
/// back, as Spicy's dock does over a Canvas. `right` aligns the title to the
/// right, for the swapped side. With `timeline` the progress bar stays in
/// view under the title, Spicy's Timeline Outside Media Box, and only the
/// row of buttons under it comes and goes.
fn dock(
    app: &mut App,
    ui: &mut egui::Ui,
    rect: Rect,
    right: bool,
    chrome: f32,
    lift: Option<f32>,
    timeline: bool,
) {
    let mut now_owned = None;
    let Some(now) = app.frame_now_or_owned(&mut now_owned) else {
        return;
    };
    // Where the title settles: over all the controls, or over the row of
    // buttons alone when the progress bar stays and settles with it.
    let fall = if timeline {
        DOCK_CONTROLS - DOCK_TIMELINE - 14.0
    } else {
        DOCK_CONTROLS - 18.0
    };
    let drop = if let Some(awake) = lift {
        // Eased, so the title glides rather than tracking the fade; it
        // follows the controls coming and going, not their dimming.
        let t = 1.0 - awake;
        (t * t * (3.0 - 2.0 * t)) * fall
    } else {
        0.0
    };
    let head = Rect::from_min_size(rect.min + vec2(0.0, drop), vec2(rect.width(), DOCK_HEAD));
    let mut text = ui.new_child(UiBuilder::new().max_rect(head).layout(Layout::top_down(
        if right { Align::Max } else { Align::Min },
    )));
    text.spacing_mut().item_spacing.y = 1.0;
    // A long title scrolls across, as Spicy's does.
    let reduced = app.motion.reduced();
    let title = widgets::marquee_line(
        &mut text,
        &now.title,
        theme::lyrics_face(800, 27.0),
        Color32::WHITE,
        reduced,
    );
    let mut picked = None;
    if let Some(page) = title_page(now)
        && widgets::as_link(&text, title, &now.title, Color32::WHITE).clicked()
    {
        picked = Some(Action::Open(page));
    }
    let style = SongStyle {
        title: theme::lyrics_face(800, 27.0),
        title_color: Color32::WHITE,
        by: theme::medium(17.0),
        by_color: Color32::from_white_alpha(175),
        reduced,
        suggested: None,
    };
    let line = byline(app, now);
    let mut by = |ui: &mut egui::Ui| {
        let clicked = artists_line(ui, now, &line, true, &style);
        picked = clicked.or(picked.take());
    };
    if !now.is_episode && app.playing_suggestion(&now.uri) {
        // The badge comes before the artists on either side of the screen.
        text.spacing_mut().interact_size.y = 0.0;
        text.spacing_mut().item_spacing.x = 7.0;
        let badge = |ui: &mut egui::Ui| {
            widgets::suggestion_badge(ui, &theme::Palette::dark(), app.locale, 17.0);
        };
        if right {
            let line = vec2(text.available_width(), 21.0);
            text.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| {
                // The badge's room, kept from a line too long for it.
                let words = vec2((ui.available_width() - 24.0).max(0.0), 21.0);
                ui.allocate_ui(words, by);
                badge(ui);
            });
        } else {
            text.horizontal(|ui| {
                badge(ui);
                by(ui);
            });
        }
    } else {
        by(&mut text);
    }
    app.actions.extend(picked);
    let controls = Rect::from_min_max(pos2(rect.left(), rect.top() + DOCK_HEAD), rect.max);
    if timeline {
        let bar = Rect::from_min_size(
            controls.min + vec2(0.0, drop),
            vec2(controls.width(), DOCK_TIMELINE),
        );
        dock_timeline(app, ui, bar);
        if chrome > 0.01 {
            let buttons = Rect::from_min_max(
                pos2(controls.left(), controls.top() + DOCK_TIMELINE),
                controls.max,
            );
            let mut faded = ui.new_child(UiBuilder::new().max_rect(buttons));
            faded.multiply_opacity(chrome);
            dock_buttons(app, &mut faded, buttons);
        }
    } else if chrome > 0.01 {
        let mut faded = ui.new_child(UiBuilder::new().max_rect(controls));
        faded.multiply_opacity(chrome);
        dock_controls(app, &mut faded, controls);
    }
}

/// Spicy's NowBar bar: a rounded white fill over a faint track that
/// thickens under the pointer, with a light running along it while
/// `loading`. `thin_slider` takes the input and gives the
/// keyboard and screen readers their slider; its own look is hidden.
#[allow(clippy::too_many_arguments)]
fn bar_slider(
    ui: &mut egui::Ui,
    rect: Rect,
    id: egui::Id,
    label: &str,
    value: f32,
    wheel_step: Option<f32>,
    thickness: f32,
    loading: bool,
    preview: Option<&dyn Fn(f32) -> String>,
) -> super::widgets::SliderEvent {
    use super::widgets::{SliderEvent, thin_slider};
    let palette = theme::Palette::dark();
    let mut input = ui.new_child(
        UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    input.multiply_opacity(0.0);
    let event = thin_slider(
        &mut input,
        &palette,
        id,
        label,
        value,
        rect.width(),
        wheel_step,
    );
    let held = ui.data(|data| data.get_temp::<f32>(id));
    let shown = match &event {
        SliderEvent::Dragging(v) | SliderEvent::Committed(v) => *v,
        SliderEvent::None => held.unwrap_or(value),
    }
    .clamp(0.0, 1.0);
    let hot = ui.is_enabled() && (held.is_some() || ui.rect_contains_pointer(rect.expand(4.0)));
    let grow = ui.ctx().animate_bool_with_time(
        id.with("grow"),
        hot,
        crate::motion::seconds(ui.ctx(), 0.15),
    );
    let h = thickness * (1.0 + 0.35 * grow);
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), h));
    let radius = (h / 2.0).round() as u8;
    let painter = ui.painter();
    painter.rect_filled(track, radius, Color32::from_white_alpha(50));
    if shown > 0.0 {
        let fill = Rect::from_min_size(track.min, vec2((track.width() * shown).max(h), h));
        painter.rect_filled(fill, radius, Color32::from_white_alpha(240));
    }
    if loading {
        super::widgets::paint_sheen(ui, track, Color32::from_white_alpha(90));
    }
    // Spicy's scrub preview: a small bubble above the bar with the value at
    // the pointer while hovering, or the dragged value while held.
    if hot && let Some(preview) = preview {
        let pointer = ui.ctx().pointer_latest_pos();
        let frac = pointer.map_or(shown, |p| {
            ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0)
        });
        let text = preview(if held.is_some() { shown } else { frac });
        let galley = painter.layout_no_wrap(text, theme::medium(12.0), Color32::WHITE);
        let size = galley.size() + vec2(12.0, 6.0);
        // A bubble wider than the slider has no room to follow the pointer
        // (`clamp` panics on reversed bounds), so it stays centred on it.
        let (lo, hi) = (
            rect.left() + size.x / 2.0 + 4.0,
            rect.right() - size.x / 2.0 - 4.0,
        );
        let x = if lo <= hi {
            (rect.left() + rect.width() * frac).clamp(lo, hi)
        } else {
            rect.center().x
        };
        let bubble = Rect::from_center_size(pos2(x, rect.top() - 10.0 - size.y / 2.0), size);
        painter.rect_filled(bubble, 4.0, Color32::from_black_alpha(210));
        painter.galley(
            pos2(
                bubble.center().x - galley.size().x / 2.0,
                bubble.center().y - galley.size().y / 2.0,
            ),
            galley,
            Color32::WHITE,
        );
    }
    event
}

/// The controls of the full-screen dock, filling `rect`: the progress bar
/// with its times under it, then the save heart, the transport and the
/// volume on one row, as Spicy's NowBar lays them out.
fn dock_controls(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let timeline = Rect::from_min_size(rect.min, vec2(rect.width(), DOCK_TIMELINE));
    dock_timeline(app, ui, timeline);
    let buttons = Rect::from_min_max(pos2(rect.left(), timeline.bottom()), rect.max);
    dock_buttons(app, ui, buttons);
}

/// Full screen's seek bar in `bar`: drags preview the position, a release
/// seeks to it.
fn seek_bar(app: &mut App, ui: &mut egui::Ui, bar: Rect, id: egui::Id, thickness: f32) {
    use super::widgets::SliderEvent;
    let mut now_owned = None;
    let Some(now) = app.frame_now_or_owned(&mut now_owned) else {
        return;
    };
    let (position, duration) = (now.position_ms, now.duration_ms);
    let loading = now.loading;
    let fraction = if duration > 0 {
        position as f32 / duration as f32
    } else {
        0.0
    };
    match bar_slider(
        ui,
        bar,
        id,
        &gettext(app.locale, "Playback position (%)"),
        app.seek_preview.unwrap_or(fraction),
        None,
        thickness,
        loading && !app.motion.reduced(),
        Some(&|f| crate::util::format_duration_ms((f * duration as f32) as u32)),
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
}

/// The time shown at the start of full screen's progress bar: where the
/// song is, or where a drag would seek it to, and the song's length.
fn timeline_times(app: &App) -> Option<(u32, u32)> {
    let mut now_owned = None;
    let now = app.frame_now_or_owned(&mut now_owned)?;
    let (position, duration) = (now.position_ms, now.duration_ms);
    let shown = app
        .seek_preview
        .map_or(position, |fraction| (fraction * duration as f32) as u32);
    Some((shown, duration))
}

/// The dock's progress bar across `rect` with its times under its ends.
fn dock_timeline(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let bar = Rect::from_min_size(rect.min, vec2(rect.width(), 16.0));
    seek_bar(app, ui, bar, egui::Id::unique("dock-seek"), 6.0);
    let Some((shown, duration)) = timeline_times(app) else {
        return;
    };
    let times = rect.top() + 26.0;
    let dim = Color32::from_white_alpha(165);
    ui.painter().text(
        pos2(rect.left(), times),
        egui::Align2::LEFT_CENTER,
        crate::util::format_duration_ms(shown),
        theme::medium(13.0),
        dim,
    );
    ui.painter().text(
        pos2(rect.right(), times),
        egui::Align2::RIGHT_CENTER,
        crate::util::format_duration_ms(duration),
        theme::medium(13.0),
        dim,
    );
}

/// How tall full screen's progress bar is between the cover and the song,
/// for a cover `side` wide: Spicy's header timeline, 4.5cqw over the bar
/// and 3cqw under it.
fn header_timeline_height(side: f32) -> f32 {
    side * 0.075 + HEADER_TIMELINE_ROW
}

/// The row the header timeline's bar and times sit on.
const HEADER_TIMELINE_ROW: f32 = 18.0;

/// Full screen's progress bar between the cover and the song, in view
/// whether or not the controls are, Spicy's header timeline: the time at
/// its start, the bar, then the song's length.
fn header_timeline(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let side = rect.width();
    let row = Rect::from_min_size(
        pos2(rect.left(), rect.top() + side * 0.045),
        vec2(side, HEADER_TIMELINE_ROW),
    );
    let Some((_, duration)) = timeline_times(app) else {
        return;
    };
    let font = theme::medium((side * 0.032).clamp(12.0, 15.0));
    let dim = Color32::from_white_alpha(165);
    // Room for the song's length either end, so the bar does not shift as
    // the position's numbers change.
    let label = ui
        .painter()
        .layout_no_wrap(crate::util::format_duration_ms(duration), font.clone(), dim)
        .size()
        .x
        + side * 0.03;
    let bar = Rect::from_min_max(
        pos2(row.left() + label, row.top()),
        pos2(row.right() - label, row.bottom()),
    );
    if bar.width() > 1.0 {
        seek_bar(
            app,
            ui,
            bar,
            egui::Id::unique("header-seek"),
            (side * 0.012).clamp(4.0, 7.0),
        );
    }
    // After the bar, so a drag's time shows in the frame it moves.
    let Some((shown, duration)) = timeline_times(app) else {
        return;
    };
    ui.painter().text(
        pos2(row.left(), row.center().y),
        egui::Align2::LEFT_CENTER,
        crate::util::format_duration_ms(shown),
        font.clone(),
        dim,
    );
    ui.painter().text(
        pos2(row.right(), row.center().y),
        egui::Align2::RIGHT_CENTER,
        crate::util::format_duration_ms(duration),
        font,
        dim,
    );
}

/// The dock's row under the progress bar, filling `rect`: the save heart at
/// the start, the transport centred on the play button and, with the Volume
/// slider setting on, the volume at the end.
fn dock_buttons(app: &mut App, ui: &mut egui::Ui, rect: Rect) {
    use super::widgets::SliderEvent;
    let mut now_owned = None;
    let Some(now) = app.frame_now_or_owned(&mut now_owned) else {
        return;
    };
    let palette = theme::Palette::dark();
    let locale = app.locale;
    // Copy out every field read below: the app is mutated (volume preview,
    // action pushes) while these are used, so the borrowed `now` must end
    // here. The uri is the one String cloned per frame.
    let is_episode = now.is_episode;
    let uri = now.uri.clone();
    let shuffle = now.shuffle;
    let smart = shuffle && app.smart_shuffle();
    let playing = now.playing;
    let repeat = now.repeat;
    let can_set_volume = now.can_set_volume;
    let volume_percent = now.volume_percent;
    let row_y = rect.center().y;
    let w = rect.width();
    let white = Color32::WHITE;
    let soft = Color32::from_white_alpha(225);
    let lit = |on: bool| if on { palette.accent } else { soft };
    let at = |fraction: f32| pos2(rect.left() + w * fraction, row_y);
    let button = |ui: &mut egui::Ui, centre: egui::Pos2, icon_size: f32| {
        let edge = icon_size + theme::ICON_BUTTON_PAD;
        ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_center_size(centre, vec2(edge, edge)))
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        )
    };
    let scale = (w / 560.0).clamp(0.8, 1.2);
    if !is_episode {
        let saved = app.is_saved(&uri).unwrap_or(false);
        let (icon, tip) = if saved {
            (
                Icon::HeartFilled,
                gettext(locale, "Remove from Liked Songs"),
            )
        } else {
            (Icon::Heart, gettext(locale, "Save to Liked Songs"))
        };
        let size = 26.0 * scale;
        let centre = pos2(
            rect.left() + (size + theme::ICON_BUTTON_PAD) / 2.0 - 6.0,
            row_y,
        );
        let reduced = app.motion.reduced();
        if transport::animated(
            &mut button(ui, centre, size),
            egui::Id::unique("dock-heart"),
            reduced,
            transport::Glyph::Plain,
            |ui| theme::icon_button(ui, icon, size, white, white, &tip),
        )
        .clicked()
        {
            app.actions.push(Action::ToggleSaved(uri.clone()));
        }
    }
    let slot = 0.115;
    let small = 20.0 * scale;
    let skip = 26.0 * scale;
    let reduced = app.motion.reduced();
    let mut row = transport::Row::begin(ui.ctx(), egui::Id::unique("dock-transport"));
    if row
        .control(
            &mut button(ui, at(0.5 - 2.0 * slot), small),
            egui::Id::unique("dock-shuffle"),
            reduced,
            transport::Glyph::Plain,
            |ui| {
                let label = super::player_bar::shuffle_label(app, smart);
                let (icon, size) = super::player_bar::shuffle_glyph(smart, small);
                theme::icon_button(ui, icon, size, lit(shuffle), white, &label)
            },
        )
        .clicked()
    {
        app.actions.push(Action::CycleShuffle);
    }
    if row
        .control(
            &mut button(ui, at(0.5 - slot), skip),
            egui::Id::unique("dock-previous"),
            reduced,
            transport::Glyph::Skip { forward: false },
            |ui| {
                theme::icon_button(
                    ui,
                    Icon::SkipBackFilled,
                    skip,
                    white,
                    white,
                    &gettext(locale, "Previous"),
                )
            },
        )
        .clicked()
    {
        app.actions.push(Action::Previous);
    }
    let (icon, tip) = if playing {
        (Icon::PauseFilled, gettext(locale, "Pause"))
    } else {
        (Icon::PlayFilled, gettext(locale, "Play"))
    };
    let play = 36.0 * scale;
    if row
        .control(
            &mut button(ui, at(0.5), play),
            egui::Id::unique("dock-play"),
            reduced,
            transport::Glyph::PlayPause { playing },
            |ui| theme::icon_button(ui, icon, play, white, white, &tip),
        )
        .clicked()
    {
        app.actions.push(Action::TogglePlay);
    }
    if row
        .control(
            &mut button(ui, at(0.5 + slot), skip),
            egui::Id::unique("dock-next"),
            reduced,
            transport::Glyph::Skip { forward: true },
            |ui| {
                theme::icon_button(
                    ui,
                    Icon::SkipForwardFilled,
                    skip,
                    white,
                    white,
                    &gettext(locale, "Next"),
                )
            },
        )
        .clicked()
    {
        app.actions.push(Action::Next);
    }
    let (icon, on, tip) = match repeat {
        crate::player::RepeatMode::Off => (Icon::Repeat, false, gettext(locale, "Repeat")),
        crate::player::RepeatMode::Context => (Icon::Repeat, true, gettext(locale, "Repeat one")),
        crate::player::RepeatMode::Track => (Icon::Repeat1, true, gettext(locale, "Repeat off")),
    };
    if row
        .control(
            &mut button(ui, at(0.5 + 2.0 * slot), small),
            egui::Id::unique("dock-repeat"),
            reduced,
            transport::Glyph::Plain,
            |ui| theme::icon_button(ui, icon, small, lit(on), white, &tip),
        )
        .clicked()
    {
        app.actions.push(Action::CycleRepeat);
    }
    row.end(ui.ctx());
    if !app.settings.lyrics_volume_slider {
        return;
    }
    // The volume: its icon, then a bar to the end of the row.
    let volume_left = rect.left() + w * (0.5 + 2.6 * slot);
    let volume = Rect::from_min_max(
        pos2(volume_left, row_y - 16.0),
        pos2(rect.right(), row_y + 16.0),
    );
    let mut volume_ui = ui.new_child(UiBuilder::new().max_rect(volume));
    volume_ui.add_enabled_ui(can_set_volume, |ui| {
        let shown = app.volume_preview.unwrap_or(volume_percent as f32 / 100.0);
        let icon = if shown <= 0.0 {
            Icon::VolumeX
        } else if shown < 0.5 {
            Icon::Volume1
        } else {
            Icon::Volume2
        };
        let size = 18.0;
        let edge = size + theme::ICON_BUTTON_PAD;
        let mut mute = ui.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_center_size(
                    pos2(volume.left() + edge / 2.0, row_y),
                    vec2(edge, edge),
                ))
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if theme::icon_button(&mut mute, icon, size, soft, white, &gettext(locale, "Mute"))
            .clicked()
        {
            app.actions.push(Action::ToggleMute);
        }
        let track = Rect::from_min_max(
            pos2(volume.left() + edge, row_y - 8.0),
            pos2(volume.right(), row_y + 8.0),
        );
        match bar_slider(
            ui,
            track,
            egui::Id::unique("dock-volume"),
            &gettext(locale, "Volume (%)"),
            shown,
            Some(0.05),
            8.0,
            false,
            Some(&|f| {
                let pct = (f * 100.0).round() as u32;
                format!("{pct}%")
            }),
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
/// edge, so the cover itself is the player. With `timeline` the progress
/// bar is on the veil too, under the transport, Spicy's layout with
/// Timeline Outside Media Box off.
fn cover_controls(app: &mut App, ui: &mut egui::Ui, art: Rect, timeline: bool) {
    let mut now_owned = None;
    let Some(now) = app.frame_now_or_owned(&mut now_owned) else {
        return;
    };
    let locale = app.locale;
    // Copy out every field read below (see dock_controls): the app is
    // mutated while these are used, so the borrowed `now` must end here.
    let is_episode = now.is_episode;
    let uri = now.uri.clone();
    let playing = now.playing;
    let repeat = now.repeat;
    let shuffle = now.shuffle;
    let smart = shuffle && app.smart_shuffle();
    let (position, duration) = (now.position_ms, now.duration_ms);
    let loading = now.loading;
    let can_set_volume = now.can_set_volume;
    let volume_percent = now.volume_percent;
    // A seek held past the cover's edge keeps the controls up.
    let hovered =
        ui.rect_contains_pointer(art.expand(4.0)) || (timeline && app.seek_preview.is_some());
    let shown = ui.ctx().animate_bool_with_time(
        egui::Id::unique(("cover-controls", art.left() as i32)),
        hovered,
        crate::motion::seconds(ui.ctx(), 0.2),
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
    if !is_episode {
        let saved = app.is_saved(&uri).unwrap_or(false);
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
        if transport::animated(
            &mut cell,
            egui::Id::unique("cover-heart"),
            app.motion.reduced(),
            transport::Glyph::Plain,
            |ui| theme::icon_button(ui, icon, size * 0.24, white, white, &tip),
        )
        .clicked()
        {
            app.actions.push(Action::ToggleSaved(uri.clone()));
        }
    }
    // The transport across the foot, raised over the progress bar when it
    // is on the veil too (Spicy's PlaybackControls, 12cqh up rather than
    // 6.5cqh).
    let row_y = art.bottom() - size * if timeline { 0.19 } else { 0.115 };
    let slot = size * 0.7 / 5.0;
    let left = art.center().x - size * 0.35;
    let (play_icon, play_tip) = if playing {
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
    let (repeat_icon, repeat_on, repeat_tip) = match repeat {
        crate::player::RepeatMode::Off => (Icon::Repeat, false, gettext(locale, "Repeat")),
        crate::player::RepeatMode::Context => (Icon::Repeat, true, gettext(locale, "Repeat one")),
        crate::player::RepeatMode::Track => (Icon::Repeat1, true, gettext(locale, "Repeat off")),
    };
    let buttons = [
        (
            Icon::Shuffle,
            0.06,
            lit(shuffle),
            super::player_bar::shuffle_label(app, smart),
            Action::CycleShuffle,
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
    let reduced = app.motion.reduced();
    let mut row = transport::Row::begin(over.ctx(), egui::Id::unique("cover-transport"));
    for (index, (icon, scale, colour, tip, action)) in buttons.into_iter().enumerate() {
        let motion = match action {
            Action::Previous => transport::Glyph::Skip { forward: false },
            Action::Next => transport::Glyph::Skip { forward: true },
            Action::TogglePlay => transport::Glyph::PlayPause { playing },
            _ => transport::Glyph::Plain,
        };
        let centre = pos2(left + slot * (index as f32 + 0.5), row_y);
        let glyph = size * scale;
        let (icon, glyph) = if matches!(action, Action::CycleShuffle) {
            super::player_bar::shuffle_glyph(smart, glyph)
        } else {
            (icon, glyph)
        };
        let mut cell = over.new_child(
            UiBuilder::new()
                .max_rect(Rect::from_center_size(
                    centre,
                    vec2(glyph + 16.0, glyph + 16.0),
                ))
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if row
            .control(
                &mut cell,
                egui::Id::unique(("cover-transport", index)),
                reduced,
                motion,
                |ui| theme::icon_button(ui, icon, glyph, colour, white, &tip),
            )
            .clicked()
        {
            app.actions.push(action);
        }
    }
    row.end(over.ctx());
    // The seek bar along the foot, its times at either end.
    if timeline {
        use super::widgets::SliderEvent;
        let fraction = if duration > 0 {
            position as f32 / duration as f32
        } else {
            0.0
        };
        let shown_ms = app
            .seek_preview
            .map_or(position, |fraction| (fraction * duration as f32) as u32);
        let bar_y = art.bottom() - size * 0.065;
        let times = (size * 0.032).clamp(11.0, 15.0);
        let edge = size * 0.06;
        let label = size * 0.11;
        let dim = Color32::from_white_alpha(200);
        over.painter().text(
            pos2(art.left() + edge, bar_y),
            egui::Align2::LEFT_CENTER,
            crate::util::format_duration_ms(shown_ms),
            theme::medium(times),
            dim,
        );
        over.painter().text(
            pos2(art.right() - edge, bar_y),
            egui::Align2::RIGHT_CENTER,
            crate::util::format_duration_ms(duration),
            theme::medium(times),
            dim,
        );
        let bar = Rect::from_min_max(
            pos2(art.left() + edge + label, bar_y - 8.0),
            pos2(art.right() - edge - label, bar_y + 8.0),
        );
        match bar_slider(
            &mut over,
            bar,
            egui::Id::unique("cover-seek"),
            &gettext(locale, "Playback position (%)"),
            app.seek_preview.unwrap_or(fraction),
            None,
            (size * 0.012).clamp(4.0, 7.0),
            loading && !app.motion.reduced(),
            Some(&|f| crate::util::format_duration_ms((f * duration as f32) as u32)),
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
    }
    // A tall volume bar at the right edge, filling from the foot, unless
    // the Volume slider setting is off.
    if can_set_volume && app.settings.lyrics_volume_slider {
        let track = Rect::from_min_size(
            pos2(art.right() - size * 0.08, art.top() + size * 0.3),
            vec2(size * 0.035, size * 0.34),
        );
        let response = over.interact(
            track.expand(8.0),
            egui::Id::unique("cover-volume"),
            Sense::click_and_drag(),
        );
        let volume = app.volume_preview.unwrap_or(volume_percent as f32 / 100.0);
        // Named like the dock's slider, so a screen reader finds the volume
        // in every full screen layout.
        response.widget_info(|| {
            egui::WidgetInfo::slider(
                true,
                f64::from(volume) * 100.0,
                gettext(locale, "Volume (%)"),
            )
        });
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
    let mut now_owned = None;
    let Some(now) = app.frame_now_or_owned(&mut now_owned) else {
        return;
    };
    // Copy out: the gestures and the canvas below take `&mut App`.
    let art_url = now.art_url.clone().or(now.art_small.clone());
    let has_art = now.art_url.is_some() || now.art_small.is_some();
    let playing = now.playing;
    let track = now.uri.clone();
    let (response, swipe, badge, badge_playing, tapped) =
        cover_gestures(app, ui, rect, playing, &track);
    let response = response.on_hover_text(cover_hint(app));
    // While dragged, the cover follows the pointer but never shows past its
    // place's sides, as Spicy's does.
    let draw = if swipe == 0.0 {
        rect
    } else {
        rect.translate(vec2(swipe, 0.0))
    };
    let radius = rect.width() * corner;
    let clip = ui.clip_rect();
    if swipe != 0.0 {
        ui.set_clip_rect(Rect::from_min_max(
            pos2(rect.left(), rect.top() - rect.height()),
            pos2(rect.right(), rect.bottom() + rect.height()),
        ));
    }
    ui.painter().add(
        egui::epaint::Shadow {
            offset: [0, 9],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(69),
        }
        .as_shape(draw, radius),
    );
    cover_change::paint(
        ui,
        &theme::Palette::dark(),
        app.backend.art(),
        cover_change::Cover {
            key: "fullscreen-lyrics",
            track: &track,
            url: art_url.as_deref(),
            direction: cover_change::direction(app.cover_skip, std::time::Instant::now()),
        },
        draw,
        radius,
    );
    if canvas {
        canvas_cover::paint(app, ui, draw, radius);
    }
    if swipe != 0.0 {
        ui.set_clip_rect(clip);
    }
    cover_badge(ui, rect, draw, badge, badge_playing);
    cover_opens_immersive(app, &response, has_art, swipe != 0.0 || tapped);
}

/// The double-tap badge: a glass disc flashing the glyph over the cover,
/// which has been drawn at `draw`.
fn cover_badge(ui: &egui::Ui, rect: Rect, draw: Rect, badge: f32, badge_playing: bool) {
    if badge <= 0.01 {
        return;
    }
    let centre = draw.center();
    let r = rect.width() * 0.16 * (0.8 + 0.2 * badge.min(1.0));
    let painter = ui.painter();
    painter.circle_filled(centre, r, Color32::from_black_alpha((89.0 * badge) as u8));
    painter.circle_stroke(
        centre,
        r,
        egui::Stroke::new(1.0, Color32::from_white_alpha((46.0 * badge) as u8)),
    );
    let icon = if badge_playing {
        Icon::PlayFilled
    } else {
        Icon::PauseFilled
    };
    theme::paint_icon(
        ui,
        icon,
        Rect::from_center_size(centre, vec2(r, r)),
        r * 0.8,
        Color32::from_white_alpha((255.0 * badge) as u8),
    );
}

/// Spicy's cover gestures: drag the cover sideways and it follows the
/// pointer; let go past a third of its width, or fling it, and the song
/// skips that way, left for next and right for previous. A double tap
/// plays or pauses. A new `track` lets go of any drag, so its cover never
/// comes in half swiped. Returns the response, the drag offset, the badge's
/// strength and whether it shows play, and whether a double tap landed
/// this frame.
fn cover_gestures(
    app: &mut App,
    ui: &egui::Ui,
    rect: Rect,
    playing: bool,
    track: &str,
) -> (egui::Response, f32, f32, bool, bool) {
    let id = ui.scope_id().with("cover-gestures");
    // Swiping to skip is experimental and off unless chosen.
    let swipes = app.settings.lyrics_cover_swipe;
    let label = if swipes {
        gettext(
            app.locale,
            "Album cover: drag sideways to skip, double-click to play or pause",
        )
    } else {
        gettext(app.locale, "Album cover: double-click to play or pause")
    };
    let sense = if swipes {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    let width = rect.width().max(1.0);
    let changed = ui.ctx().data_mut(|data| {
        let shown = data.get_temp_mut_or_default::<String>(id.with("track"));
        let changed = *shown != *track;
        if changed {
            track.clone_into(shown);
        }
        changed
    });
    if changed {
        ui.ctx()
            .data_mut(|data| data.insert_temp(id.with("offset"), 0.0_f32));
        ui.ctx().animate_value_with_time(id.with("swipe"), 0.0, 0.0);
    }
    let mut offset = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(id.with("offset")))
        .unwrap_or(0.0);
    if response.dragged() {
        offset = (offset + response.drag_delta().x).clamp(-width, width);
        ui.ctx()
            .data_mut(|data| data.insert_temp(id.with("offset"), offset));
    }
    let holding = response.dragged() || response.is_pointer_button_down_on();
    let target = if holding { offset } else { 0.0 };
    // Held, the cover tracks the pointer exactly; released, it eases back.
    let swipe = ui.ctx().animate_value_with_time(
        id.with("swipe"),
        target,
        if holding || app.motion.reduced() {
            0.0
        } else {
            0.28
        },
    );
    if response.drag_stopped() {
        let velocity = ui.input(|input| input.pointer.velocity().x);
        // Past a third of the way, or a fling of a thousand points a second.
        if offset <= -width / 3.0 || velocity < -1000.0 {
            app.actions.push(Action::Next);
        } else if offset >= width / 3.0 || velocity > 1000.0 {
            app.actions.push(Action::Previous);
        }
    }
    if !holding {
        ui.ctx()
            .data_mut(|data| data.insert_temp(id.with("offset"), 0.0));
    }
    let tapped = response.double_clicked();
    let now = ui.input(|input| input.time);
    if tapped {
        app.actions.push(Action::TogglePlay);
        ui.ctx()
            .data_mut(|data| data.insert_temp(id.with("badge-at"), now));
        ui.ctx()
            .data_mut(|data| data.insert_temp(id.with("badge-playing"), !playing));
    }
    // The badge pops in, holds for 350 ms, then fades over 300 ms, as Spicy's
    // badge animation does.
    let at = ui
        .ctx()
        .data(|data| data.get_temp::<f64>(id.with("badge-at")))
        .unwrap_or(f64::NEG_INFINITY);
    let target = if now - at < 0.35 { 1.0 } else { 0.0 };
    let span = if tapped { 0.08 } else { 0.3 };
    let badge = ui.ctx().animate_value_with_time(
        id.with("badge"),
        target,
        if app.motion.reduced() { 0.0 } else { span },
    );
    let badge_playing = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(id.with("badge-playing")))
        .unwrap_or(true);
    (response, swipe, badge, badge_playing, tapped)
}

/// The cover's tooltip: its gestures, with swiping only when it is on.
fn cover_hint(app: &App) -> std::borrow::Cow<'static, str> {
    if app.settings.lyrics_cover_swipe {
        gettext(
            app.locale,
            "Drag sideways to skip, double-click to play or pause",
        )
    } else {
        gettext(app.locale, "Double-click to play or pause")
    }
}

/// The song's name (weight 900 on desktop; the heaviest here) at 0.95 and
/// the artists at 0.7. Returns the page a click on either picked.
fn song_text(
    app: &App,
    ui: &mut egui::Ui,
    rect: Rect,
    title: f32,
    artists: f32,
    align: Align,
    centred: bool,
) -> Option<Action> {
    let mut now_owned = None;
    let now = app.frame_now_or_owned(&mut now_owned)?;
    let layout = if centred {
        Layout::top_down(align)
            .with_main_align(Align::Center)
            .with_main_justify(true)
    } else {
        Layout::top_down(align)
    };
    let mut text = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    text.spacing_mut().item_spacing.y = 2.0;
    // A long title scrolls across instead of running out, as Spicy's does.
    let reduced = app.motion.reduced();
    let style = SongStyle {
        title: theme::lyrics_face(700, title),
        title_color: Color32::from_white_alpha(242),
        by: theme::regular(artists),
        by_color: Color32::from_white_alpha(179),
        reduced,
        suggested: (!now.is_episode && app.playing_suggestion(&now.uri))
            .then(|| (theme::Palette::dark(), app.locale)),
    };
    let key = text.scope_id().with("song-text-swap");
    let artists_line = byline(app, now);
    song_swap(
        &mut text,
        key,
        now,
        &artists_line,
        reduced,
        |ui, song, by, live| {
            if centred {
                ui.vertical(|ui| song_lines(ui, now, song, by, live, &style))
                    .inner
            } else {
                song_lines(ui, now, song, by, live, &style)
            }
        },
    )
}

/// How a song's title and artist lines are set.
struct SongStyle {
    title: egui::FontId,
    title_color: Color32,
    by: egui::FontId,
    by_color: Color32,
    reduced: bool,
    /// Smart Shuffle suggested the song: its badge goes before the artists.
    suggested: Option<(theme::Palette, crate::i18n::Locale)>,
}

/// The page a click on the song's title opens: its album, or an episode's
/// show, as Spicy's NowBar links its SongName (ROADMAP 7.2).
fn title_page(now: &crate::app::NowPlaying) -> Option<crate::model::Page> {
    use crate::model::Page;
    if now.is_episode {
        now.show_id.clone().map(Page::Show)
    } else {
        now.album_id.clone().map(Page::Album)
    }
}

/// The page a click on a faded artist line opens, when the artists do not
/// fit as links of their own: the first artist Spotify knows, or an
/// episode's show.
fn by_page(now: &crate::app::NowPlaying) -> Option<crate::model::Page> {
    use crate::model::Page;
    if now.is_episode || now.artists.is_empty() {
        return now.show_id.clone().map(Page::Show);
    }
    now.artists
        .iter()
        .find_map(|artist| artist.id.clone())
        .map(Page::Artist)
}

/// The song's title and artists. On the `live` pair the title links its
/// album and each artist their page, as Spicy's NowBar does; the pair
/// leaving in a song swap is plain text, drawn once more on its way out.
/// Returns the page a click picked.
fn song_lines(
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    title: &str,
    by: &str,
    live: bool,
    style: &SongStyle,
) -> Option<Action> {
    let mut picked = None;
    // A long title scrolls across, as Spicy's does.
    let response = widgets::marquee_line(
        ui,
        title,
        style.title.clone(),
        style.title_color,
        style.reduced,
    );
    if live
        && let Some(page) = title_page(now)
        && widgets::as_link(ui, response, title, style.title_color).clicked()
    {
        picked = Some(Action::Open(page));
    }
    let Some((palette, locale)) = style.suggested.as_ref().filter(|_| live) else {
        return artists_line(ui, now, by, live, style).or(picked);
    };
    let side = (style.by.size * 1.1).round();
    ui.spacing_mut().interact_size.y = 0.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = side * 0.45;
        widgets::suggestion_badge(ui, palette, *locale, side);
        artists_line(ui, now, by, live, style)
    })
    .inner
    .or(picked)
}

/// The song's artists, for [`song_lines`].
fn artists_line(
    ui: &mut egui::Ui,
    now: &crate::app::NowPlaying,
    by: &str,
    live: bool,
    style: &SongStyle,
) -> Option<Action> {
    let mut picked = None;
    let size = crate::bidi::layout_line(ui.painter(), by, style.by.clone(), style.by_color).size();
    let width = size.x;
    // With the release year beside them, the line is no longer just the
    // artists, so it stays one link.
    let separate = live
        && by == now.subtitle
        && !now.is_episode
        && now.artists.len() > 1
        && !crate::bidi::is_rtl(by)
        && width + 1.0 <= ui.available_width();
    if separate {
        // Each artist a link of its own, for as long as they fit.
        let height = size.y;
        ui.allocate_ui_with_layout(
            vec2(width + 1.0, height),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (index, artist) in now.artists.iter().enumerate() {
                    if index > 0 {
                        theme::text(ui, ", ", style.by.clone(), style.by_color);
                    }
                    let Some(id) = &artist.id else {
                        theme::text(ui, &artist.name, style.by.clone(), style.by_color);
                        continue;
                    };
                    if theme::link(ui, &artist.name, style.by.clone(), style.by_color).clicked() {
                        picked = Some(Action::Open(crate::model::Page::Artist(id.clone())));
                    }
                }
            },
        );
        return picked;
    }
    let response = widgets::marquee_line(ui, by, style.by.clone(), style.by_color, style.reduced);
    if live
        && let Some(page) = by_page(now)
        && widgets::as_link(ui, response, by, style.by_color).clicked()
    {
        picked = Some(Action::Open(page));
    }
    picked
}

/// The line under a song's title in the lyrics views: its artists, with
/// the release year beside them when the Release year setting asks.
fn byline(app: &App, now: &crate::app::NowPlaying) -> String {
    let year = app.settings.lyrics_release_year;
    if year == crate::settings::ReleaseYear::Off {
        return now.subtitle.clone();
    }
    year.beside(&now.subtitle, app.release_year(now).as_deref())
}

/// How long a song's title and artist take to hand over to the next song's.
const SONG_SWAP_S: f64 = 0.28;
/// How far, in points, the outgoing pair rises away and the incoming one
/// rises from.
pub(crate) const SONG_SWAP_RISE: f32 = 10.0;

/// A song's title and artist rising into place when the song changes, for
/// text that carries links and cannot be drawn twice, as in the player bar:
/// [`Arrival::begin`] before drawing it, [`Arrival::shown`] as its opacity,
/// and [`Arrival::end`] after, which lifts what was drawn in between.
pub(crate) struct Arrival {
    layer: egui::LayerId,
    start: egui::layers::ShapeIdx,
    shown: f32,
}

/// The song an [`Arrival`] last saw under its key, and when it changed.
#[derive(Clone, Default)]
struct ArrivalState {
    uri: String,
    since: Option<f64>,
}

impl Arrival {
    pub(crate) fn begin(ui: &egui::Ui, key: egui::Id, uri: &str, reduced: bool) -> Self {
        let time = ui.input(|i| i.time);
        let mut state: ArrivalState = ui.data(|data| data.get_temp(key)).unwrap_or_default();
        if state.uri != uri {
            state.since = (!state.uri.is_empty() && !reduced).then_some(time);
            state.uri = uri.to_string();
        }
        if reduced {
            // Turned on mid-arrival: the text is simply there.
            state.since = None;
        }
        let progress = state.since.map_or(1.0, |since| {
            ((time - since) / SONG_SWAP_S).clamp(0.0, 1.0) as f32
        });
        ui.data_mut(|data| data.insert_temp(key, state));
        if progress < 1.0 {
            ui.ctx().request_repaint();
        }
        let layer = ui.layer_id();
        let start = ui.ctx().graphics(|graphics| {
            graphics
                .get(layer)
                .map_or(egui::layers::ShapeIdx(0), egui::layers::PaintList::next_idx)
        });
        Self {
            layer,
            start,
            shown: 1.0 - (1.0 - progress).powi(3),
        }
    }

    /// How far the text has arrived, from 0 to 1, for its opacity.
    pub(crate) fn shown(&self) -> f32 {
        self.shown
    }

    pub(crate) fn end(self, ui: &egui::Ui) {
        if self.shown >= 1.0 {
            return;
        }
        let rise = egui::emath::TSTransform::from_translation(vec2(
            0.0,
            (1.0 - self.shown) * SONG_SWAP_RISE,
        ));
        ui.ctx().graphics_mut(|graphics| {
            let list = graphics.entry(self.layer);
            let end = list.next_idx();
            list.transform_range(self.start, end, rise);
        });
    }
}

/// The title and artist last drawn under one key, and the pair they replaced
/// while it is still leaving.
#[derive(Clone, Default)]
struct SongSwap {
    uri: String,
    title: String,
    subtitle: String,
    leaving: Option<(String, String)>,
    since: f64,
}

/// Draws a song's title and artist with `draw`, handing over when the song
/// changes: the old pair rises out and fades while the new one rises in, as
/// BitChord's player does, instead of the text snapping. Reduced motion, and
/// the first song a view shows, swap at once.
fn song_swap(
    ui: &mut egui::Ui,
    key: egui::Id,
    now: &crate::app::NowPlaying,
    subtitle: &str,
    reduced: bool,
    mut draw: impl FnMut(&mut egui::Ui, &str, &str, bool) -> Option<Action>,
) -> Option<Action> {
    let time = ui.input(|i| i.time);
    let mut swap: SongSwap = ui.data(|data| data.get_temp(key)).unwrap_or_default();
    if swap.uri != now.uri {
        swap.leaving = (!swap.uri.is_empty() && !reduced).then(|| {
            (
                std::mem::take(&mut swap.title),
                std::mem::take(&mut swap.subtitle),
            )
        });
        swap.uri.clone_from(&now.uri);
        swap.since = time;
    }
    // Metadata can arrive after the song does; the newest text always shows.
    swap.title.clone_from(&now.title);
    swap.subtitle = subtitle.to_owned();
    let progress = ((time - swap.since) / SONG_SWAP_S).clamp(0.0, 1.0) as f32;
    if progress >= 1.0 || reduced {
        // Done, or reduced motion turned on mid-swap: only the new pair.
        swap.leaving = None;
    }
    let leaving = swap.leaving.clone();
    ui.data_mut(|data| data.insert_temp(key, swap));
    let Some((old_title, old_subtitle)) = leaving else {
        return draw(ui, &now.title, subtitle, true);
    };
    ui.ctx().request_repaint();
    let eased = 1.0 - (1.0 - progress).powi(3);
    let rise = |y: f32| egui::emath::TSTransform::from_translation(vec2(0.0, y));
    let arrived = ui.with_visual_transform(rise((1.0 - eased) * SONG_SWAP_RISE), |ui| {
        ui.multiply_opacity(eased);
        draw(ui, &now.title, subtitle, true)
    });
    let mut out = ui.new_child(
        UiBuilder::new()
            .max_rect(arrived.response.rect)
            .layout(*ui.layout()),
    );
    out.multiply_opacity(1.0 - eased);
    out.with_visual_transform(rise(-eased * SONG_SWAP_RISE), |ui| {
        draw(ui, &old_title, &old_subtitle, false);
    });
    arrived.inner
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
/// saturation and brightness. A change of style crossfades over 900 ms, as
/// Spicy Lyrics Mobile's Refined Background does (`refined.rs`).
fn styled_background(app: &mut App, ui: &mut egui::Ui, rect: Rect, filter: (f32, f32)) {
    let kind = app.settings.lyrics_background;
    let now = ui.input(|input| input.time);
    let id = egui::Id::unique("lyrics-background-kind");
    let mut follow: refined::Kind = ui.ctx().data(|data| data.get_temp(id)).unwrap_or_default();
    let fading = follow.follow(kind, now).filter(|_| !app.motion.reduced());
    ui.ctx().data_mut(|data| data.insert_temp(id, follow));
    let Some((from, shown)) = fading else {
        background_layer(app, ui, rect, filter, kind, 1.0);
        return;
    };
    let (under, over, shown) = refined::layers(from, kind, shown);
    background_layer(app, ui, rect, filter, under, 1.0);
    background_layer(app, ui, rect, filter, over, shown);
    ui.ctx().request_repaint();
}

/// One background style over `rect`, at `opacity` (Kawarp, drawn on the
/// graphics card, always at full strength).
fn background_layer(
    app: &mut App,
    ui: &mut egui::Ui,
    rect: Rect,
    filter: (f32, f32),
    kind: crate::settings::LyricsBackground,
    opacity: f32,
) {
    use crate::settings::LyricsBackground;
    let mut layer = ui.new_child(UiBuilder::new().max_rect(rect));
    layer.multiply_opacity(opacity);
    let ui = &mut layer;
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    match kind {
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
            let url = background_image(app, kind);
            let blur = app.settings.lyrics_background_blur as f32;
            // Spicy's still background: the image cropped to cover the
            // page, scaled up a touch, dimmed so the words read.
            let shown = rect.expand(rect.width().max(rect.height()) * 0.06 + blur);
            still_pictures(app, ui, rect, shown, kind, url.as_deref());
            if blur > 0.0 {
                // A soft veil stands in for the blur on a still image.
                painter.rect_filled(
                    rect,
                    0,
                    Color32::from_black_alpha((blur * 4.0).min(110.0) as u8),
                );
            }
            painter.rect_filled(rect, 0, Color32::from_black_alpha(115));
        }
    }
}

/// The still background's pictures over `shown`, clipped to `rect`: a new
/// one fades in over the last and settles from a slight zoom once its
/// artwork is in, as Spicy Lyrics Mobile's Refined Background does.
fn still_pictures(
    app: &App,
    ui: &mut egui::Ui,
    rect: Rect,
    shown: Rect,
    kind: crate::settings::LyricsBackground,
    url: Option<&str>,
) {
    let now = ui.input(|input| input.time);
    let id = egui::Id::unique(("lyrics-background-still", format!("{kind:?}")));
    let mut still: refined::Still = ui.ctx().data(|data| data.get_temp(id)).unwrap_or_default();
    if app.motion.reduced() {
        still = refined::Still {
            shown: url.map(str::to_owned).or(still.shown),
            incoming: None,
        };
    } else {
        still.want(url, now);
    }
    let art = Some(app.backend.art());
    let picture = |ui: &mut egui::Ui, url: &str, zoom: f32, opacity: f32| {
        let at = Rect::from_center_size(shown.center(), shown.size() * zoom);
        let mut image_ui = ui.new_child(UiBuilder::new().max_rect(at));
        image_ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        image_ui.multiply_opacity(opacity);
        widgets::paint_cover_if_ready(&image_ui, url, at, art)
    };
    if let Some(url) = &still.shown {
        picture(ui, url, 1.0, 1.0);
    }
    if let (Some(incoming), Some((opacity, zoom))) =
        (still.incoming.clone(), still.incoming_look(now))
    {
        if picture(ui, &incoming.url, zoom, opacity) {
            still.painted(now);
        }
        still.settle(now);
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, still));
}

/// `target`, reached over about a second and a half from the colour shown
/// last time, as Spicy's Cover Colors fade between songs.
fn eased_colour(ctx: &egui::Context, key: &str, target: Color32) -> Color32 {
    let [r, g, b, a] = target.to_array();
    let channel = |name: &str, value: u8| {
        ctx.animate_value_with_time(
            egui::Id::unique((key, name)),
            f32::from(value),
            crate::motion::seconds(ctx, 1.5),
        )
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
fn background_image(app: &mut App, kind: crate::settings::LyricsBackground) -> Option<String> {
    // The frame cache first: the common case, without cloning NowPlaying.
    // `now`'s borrow ends at the `id` line, before any action is pushed.
    let fallback;
    let now: &crate::app::NowPlaying = match app.frame_now() {
        Some(now) => now,
        None => {
            fallback = app.now_playing();
            fallback.as_ref()?
        }
    };
    let cover = now.art_url.clone().or(now.art_small.clone());
    // The cover stands in for the artist while the DJ speaks.
    if kind != crate::settings::LyricsBackground::Artist || app.dj().speaking {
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
    finished: bool,
    refined: bool,
    follow_last_line: bool,
    load: Option<&LoadLine>,
    rows: CreditRows,
) {
    // Every answer is credited: a source, or "Source unknown", even when
    // the provider sent no attribution, and the writers whenever known.
    let unknown = crate::lyrics::Attribution::default();
    let attribution = lyrics.attribution.as_ref().unwrap_or(&unknown);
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
        let fade = if finished || attribution.requires_credit() {
            1.0
        } else {
            0.5
        };
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.add_space(indent);
            ui.vertical(|ui| {
                attribution_text(ui, attribution, lyrics, palette, locale, fade, false, rows);
                load_stats(ui, load, attribution, locale, palette, fade, false);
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
            attribution_text(ui, attribution, lyrics, palette, locale, 1.0, true, rows);
            load_stats(ui, load, attribution, locale, palette, 1.0, true);
        });
    ui.add_space(14.0);
}

/// Spicy Lyrics' load stats line: `Loaded in 4ms · from cache`, or the
/// request's own time. Under a millisecond reads `<1ms`, as Spicy's does.
fn load_stats_line(
    locale: crate::i18n::Locale,
    elapsed: std::time::Duration,
    from_cache: bool,
) -> String {
    let millis = elapsed.as_secs_f64() * 1000.0;
    let millis = if millis < 1.0 {
        "<1".to_owned()
    } else {
        (millis.round() as u64).to_string()
    };
    let line = if from_cache {
        // Translators: {ms} is a number of milliseconds, or "<1" under one.
        gettext(locale, "Loaded in {ms}ms · from cache")
    } else {
        // Translators: {ms} is a number of milliseconds, or "<1" under one.
        gettext(locale, "Loaded in {ms}ms")
    };
    line.replace("{ms}", &millis)
}

/// The load stats line and what its card shows.
struct LoadLine {
    text: String,
    stats: crate::app::LyricsLoadStats,
}

/// The load stats line, last under the credits, toned like the provider
/// row in either look. A click opens Spicy's card with the details.
fn load_stats(
    ui: &mut egui::Ui,
    load: Option<&LoadLine>,
    attribution: &crate::lyrics::Attribution,
    locale: crate::i18n::Locale,
    palette: &theme::Palette,
    fade: f32,
    card: bool,
) {
    let Some(load) = load else {
        return;
    };
    ui.add_space(if card { 6.0 } else { 4.0 });
    let (font, colour) = if card {
        (theme::semibold(11.0), palette.text.gamma_multiply(0.5))
    } else {
        (theme::medium(11.0), palette.dim.gamma_multiply(fade))
    };
    let id = ui.scope_id().with("load-stats");
    let hovered = ui
        .ctx()
        .data(|data| data.get_temp::<bool>(id))
        .unwrap_or(false);
    let mut text = egui::RichText::new(&load.text).font(font).color(colour);
    if hovered {
        text = text.underline();
    }
    let response = ui
        .add(
            egui::Label::new(text)
                .selectable(false)
                .sense(Sense::click()),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &load.text));
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, response.hovered()));
    let source = if attribution.source.is_empty() {
        gettext(locale, "Source unknown").into_owned()
    } else {
        crate::lyrics::attribution_title(attribution, locale)
    };
    fastframe_ui::Menu::new()
        .id(id.with("card"))
        .close_on_click_outside(true)
        .show(&response, |menu| {
            load_card(menu.ui(), &load.stats, &source, locale)
        });
}

/// Spicy's load stats card: the time, where the lyrics came from, the
/// timing and a Copy stats button.
fn load_card(
    ui: &mut egui::Ui,
    stats: &crate::app::LyricsLoadStats,
    source: &str,
    locale: crate::i18n::Locale,
) {
    let palette = theme::Palette::dark();
    let ms = |time: std::time::Duration| {
        let millis = time.as_secs_f64() * 1000.0;
        if millis < 1.0 {
            "<1".to_owned()
        } else {
            (millis.round() as u64).to_string()
        }
    };
    ui.set_width(240.0);
    ui.horizontal(|ui| {
        theme::text(ui, ms(stats.headline), theme::bold(28.0), palette.text);
        theme::text(ui, "ms", theme::semibold(14.0), palette.secondary);
    });
    let caption = if stats.stale {
        gettext(
            locale,
            "From this device's cache, while the source could not be reached",
        )
    } else if stats.from_cache {
        gettext(locale, "From this device's cache, no request needed")
    } else {
        gettext(locale, "For the lyrics request")
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(caption)
                .font(theme::regular(12.0))
                .color(palette.secondary),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    let fact = |ui: &mut egui::Ui, label: &str, value: &str| {
        egui::Sides::new().show(
            ui,
            |ui| theme::text(ui, label, theme::regular(12.5), palette.secondary),
            |ui| theme::text(ui, value, theme::semibold(12.5), palette.text),
        );
    };
    theme::text(
        ui,
        gettext(locale, "Timing"),
        theme::semibold(12.0),
        palette.dim,
    );
    let step = if stats.from_cache {
        gettext(locale, "This read")
    } else {
        gettext(locale, "Request")
    };
    fact(ui, &step, &format!("{}ms", ms(stats.read)));
    if !stats.from_cache {
        ui.add_space(6.0);
        theme::text(
            ui,
            gettext(locale, "Details"),
            theme::semibold(12.0),
            palette.dim,
        );
        fact(ui, &gettext(locale, "Source"), source);
    }
    ui.add_space(8.0);
    let copied_id = ui.scope_id().with("copied");
    let now = ui.input(|input| input.time);
    let copied = ui
        .ctx()
        .data(|data| data.get_temp::<f64>(copied_id))
        .is_some_and(|at| now - at < 1.6);
    let label = if copied {
        gettext(locale, "Copied")
    } else {
        gettext(locale, "Copy stats")
    };
    let copy = theme::soft_button(ui, &palette, Some(Icon::Copy), &label, false);
    // The card is a menu with no rows, so Tab never reaches this button
    // unless it already has the focus.
    if ui.memory(|memory| memory.focused().is_none()) {
        copy.request_focus();
    }
    if copy.clicked() {
        ui.ctx().copy_text(load_stats_copy(stats, source, locale));
        ui.ctx().data_mut(|data| data.insert_temp(copied_id, now));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(1600));
    }
}

/// What Copy stats puts on the clipboard, Spicy's one sentence.
fn load_stats_copy(
    stats: &crate::app::LyricsLoadStats,
    source: &str,
    locale: crate::i18n::Locale,
) -> String {
    let millis = stats.headline.as_secs_f64() * 1000.0;
    let ms = if millis < 1.0 {
        "<1".to_owned()
    } else {
        (millis.round() as u64).to_string()
    };
    let sentence = if stats.from_cache {
        // Translators: {ms} is a number of milliseconds, or "<1" under one.
        gettext(
            locale,
            "RustiSpot loaded these lyrics in {ms}ms from the cache.",
        )
    } else {
        // Translators: {ms} is a number of milliseconds; {source} is where
        // the lyrics came from, such as "Provided by LRCLIB".
        gettext(locale, "RustiSpot loaded these lyrics in {ms}ms. {source}.")
    };
    sentence.replace("{ms}", &ms).replace("{source}", source)
}

/// Who lyrics credit, in Spicy's order: the maker, then the uploader; an
/// uploader alone is credited as the maker, as Spicy's
/// `ApplyIsByCommunity.tsx` does.
fn credited_people(
    attribution: &crate::lyrics::Attribution,
) -> Vec<(Credited, &crate::lyrics::Credit)> {
    match (&attribution.maker, &attribution.uploader) {
        (Some(maker), Some(uploader)) => {
            vec![(Credited::Maker, maker), (Credited::Uploader, uploader)]
        }
        (Some(maker), _) => vec![(Credited::Maker, maker)],
        (None, Some(uploader)) => vec![(Credited::Maker, uploader)],
        (None, None) => Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Credited {
    Maker,
    Uploader,
}

/// The writers, the provider and the people, shared by the card and the
/// refined row, writers first as in Spicy. `fade` dims the whole block
/// while the song is still playing.
#[allow(clippy::too_many_arguments)]
fn attribution_text(
    ui: &mut egui::Ui,
    attribution: &crate::lyrics::Attribution,
    lyrics: &Lyrics,
    palette: &theme::Palette,
    locale: crate::i18n::Locale,
    fade: f32,
    card: bool,
    rows: CreditRows,
) {
    if rows != CreditRows::Source && !lyrics.song_writers.is_empty() {
        theme::text(
            ui,
            gettext(locale, "Written by {names}")
                .replace("{names}", &lyrics.song_writers.join(", ")),
            theme::regular(11.0),
            palette.dim.gamma_multiply(fade),
        );
        ui.add_space(5.0);
    }
    if rows == CreditRows::Writers {
        return;
    }
    let title = if lyrics.attribution.is_none() {
        gettext(locale, "Source unknown").into_owned()
    } else {
        crate::lyrics::attribution_title(attribution, locale)
    };
    theme::text(
        ui,
        title,
        theme::semibold(if card { 12.0 } else { 11.0 }),
        palette.text.gamma_multiply(0.9 * fade),
    );
    for (role, credit) in credited_people(attribution) {
        let verb = match role {
            Credited::Maker => gettext(locale, "Made by"),
            Credited::Uploader => gettext(locale, "Uploaded by"),
        };
        ui.add_space(4.0);
        if attribution.is_community() {
            // Keep the entire role and handle one keyboard-accessible target.
            // No third-party avatar fetches when a listener scrolls to the end.
            let name = credit.name.trim_start_matches('@');
            let label = egui::RichText::new(format!("{verb} @{name}"))
                .font(theme::semibold(12.0))
                .color(palette.text);
            let link = attribution.profile_link(credit);
            let avatar = egui::Atom::paint(vec2(18.0, 18.0), |ui, args| {
                let center = args.rect.center();
                ui.painter().circle_filled(center, 9.0, palette.accent);
                ui.painter().text(
                    center,
                    egui::Align2::CENTER_CENTER,
                    name.chars()
                        .next()
                        .unwrap_or('?')
                        .to_ascii_uppercase()
                        .to_string(),
                    theme::semibold(11.0),
                    Color32::BLACK,
                );
            });
            let button = egui::Button::new((avatar, label))
                .sense(if link.is_some() {
                    Sense::click()
                } else {
                    Sense::hover()
                })
                .wrap()
                .min_size(vec2(0.0, 27.0))
                .corner_radius(14)
                .fill(palette.accent.gamma_multiply(0.18))
                .stroke(egui::Stroke::new(1.0, palette.accent.gamma_multiply(0.5)));
            let response = ui.add(button);
            theme::focus_ring(ui, &response);
            if let Some(url) = link
                && response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            theme::text(
                ui,
                verb,
                theme::regular(11.0),
                palette.dim.gamma_multiply(fade),
            );
            let link = attribution.profile_link(credit);
            let colour = if link.is_some() {
                palette.accent
            } else {
                palette.text
            };
            let label = egui::RichText::new(&credit.name)
                .font(theme::semibold(11.0))
                .color(colour.gamma_multiply(fade));
            let Some(url) = link else {
                ui.add(egui::Label::new(label).selectable(false));
                return;
            };
            let response = ui
                .add(egui::Label::new(label).sense(Sense::click()))
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            theme::focus_ring(ui, &response);
            if response.clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        });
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
        egui::Id::unique("lyrics-backdrop-dim"),
        backdrop_dim(app.milkdrop_glow()),
        crate::motion::seconds(&ctx, 0.5),
    );
    let tint = Color32::from_gray((dim * 255.0).round() as u8);
    ui.painter()
        .with_clip_rect(rect)
        .image(texture, rect, UV, tint);
    if app.frame_now_playing() {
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
    if app.frame_now_playing() {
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
                .interact(rect, ui.scope_id().with("immersive"), Sense::click())
                .clicked()
            {
                app.actions.push(Action::LeaveImmersive);
            }
        });
}

/// How long a click on a Canvas waits for a second one before it shows the
/// loop alone, so the double click that plays or pauses never also expands it.
const CANVAS_CLICK_DELAY: f64 = 0.32;

/// Spicy Mobile's big cover, over a Canvas: how far the loop has grown to
/// fill its view, the words fading away, `0.0` to `1.0` over 400 ms with
/// CSS's `ease`. It belongs to the `track` it was opened on: a new song, or
/// one without a Canvas, starts with its words at once.
fn canvas_expansion(
    reduced: bool,
    ctx: &egui::Context,
    key: egui::Id,
    ready: bool,
    track: &str,
) -> f32 {
    let on_key = key.with("on");
    let changed = ctx.data_mut(|d| {
        let shown = d.get_temp_mut_or_default::<String>(key.with("track"));
        let changed = *shown != track;
        if changed {
            track.clone_into(shown);
        }
        changed
    });
    if !ready || changed {
        ctx.data_mut(|d| {
            d.remove::<bool>(on_key);
            d.remove::<f64>(key.with("click"));
        });
    }
    let on = ctx.data(|d| d.get_temp::<bool>(on_key)).unwrap_or(false);
    let seconds = if reduced || changed || !ready {
        0.0
    } else {
        0.4
    };
    card_tween(ctx, key.with("tween"), on, seconds, |x| {
        motion::Bezier(0.25, 0.1, 0.25, 1.0).ease(x)
    })
}

fn canvas_accessible(
    response: egui::Response,
    key: egui::Id,
    locale: crate::i18n::Locale,
) -> egui::Response {
    let expanded = response
        .ctx
        .data(|d| d.get_temp::<bool>(key.with("on")))
        .unwrap_or(false);
    let label = if expanded {
        gettext(locale, "Collapse Canvas")
    } else {
        gettext(locale, "Expand Canvas")
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{label}\n{}",
            gettext(locale, "Double-click to play or pause")
        ))
}

fn canvas_focus(response: &egui::Response) {
    if response.has_focus() {
        response
            .ctx
            .layer_painter(response.layer_id)
            .with_clip_rect(response.interact_rect)
            .rect_stroke(
                response.rect,
                8.0,
                response.ctx.global_style().visuals.selection.stroke,
                egui::StrokeKind::Inside,
            );
    }
}

/// A click on the Canvas, through any of the `hits` that cover it, turns its
/// expansion over once the double-click window has passed. A double click
/// plays or pauses instead, a triple click does nothing more, and a press
/// anywhere else drops a click still waiting, as does coming back to a view
/// long after one was left waiting.
fn canvas_click(actions: &mut Vec<Action>, hits: &[&egui::Response], key: egui::Id) {
    let Some(first) = hits.first() else {
        return;
    };
    let ctx = &first.ctx;
    let click_key = key.with("click");
    let now = ctx.input(|i| i.time);
    let any = |test: fn(&egui::Response) -> bool| hits.iter().any(|hit| test(hit));
    if any(egui::Response::double_clicked) || any(egui::Response::triple_clicked) {
        ctx.data_mut(|d| d.remove::<f64>(click_key));
        if any(egui::Response::double_clicked) {
            actions.push(Action::TogglePlay);
        }
        return;
    }
    let clicked = any(egui::Response::clicked);
    if clicked {
        ctx.data_mut(|d| d.insert_temp(click_key, now));
    }
    let Some(clicked_at) = ctx.data(|d| d.get_temp::<f64>(click_key)) else {
        return;
    };
    let pressed_elsewhere = !clicked
        && ctx.input(|i| i.pointer.any_pressed())
        && !any(egui::Response::is_pointer_button_down_on);
    let waited = now - clicked_at;
    if pressed_elsewhere || waited > CANVAS_CLICK_DELAY + CANVAS_CLICK_STALE {
        ctx.data_mut(|d| d.remove::<f64>(click_key));
    } else if waited >= CANVAS_CLICK_DELAY {
        ctx.data_mut(|d| {
            d.remove::<f64>(click_key);
            let on = d.get_temp_mut_or_default::<bool>(key.with("on"));
            *on = !*on;
        });
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(
            CANVAS_CLICK_DELAY - waited,
        ));
    }
}

/// How long past its delay a waiting click still counts. A view drawn again
/// after longer than this, such as one the listener left and came back to,
/// drops the click instead of acting on it.
const CANVAS_CLICK_STALE: f64 = 0.5;

fn panel_canvas_key() -> egui::Id {
    egui::Id::unique("now-playing-canvas-expand")
}

fn fullscreen_canvas_key() -> egui::Id {
    egui::Id::unique("fullscreen-canvas-expand")
}

/// How long a single click waits for a second one before it opens immersive
/// mode, a little over egui's double-click window, so the double tap that
/// plays or pauses never also leaves the view.
#[cfg(feature = "milkdrop")]
const IMMERSIVE_CLICK_DELAY: f64 = 0.32;

/// The cover is the way into immersive mode, when the MilkDrop backdrop is
/// chosen and there is a picture to show. `cancel` drops a click still
/// waiting, because a swipe or a double tap took the gesture.
fn cover_opens_immersive(app: &mut App, response: &egui::Response, art: bool, cancel: bool) {
    #[cfg(feature = "milkdrop")]
    {
        let key = response.id.with("immersive-click");
        let ctx = &response.ctx;
        if !(art && app.milkdrop_behind_lyrics()) || cancel {
            ctx.data_mut(|d| d.remove::<f64>(key));
            return;
        }
        let response = response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let now = ctx.input(|i| i.time);
        if response.clicked() {
            ctx.data_mut(|d| d.insert_temp(key, now));
        }
        if let Some(clicked_at) = ctx.data(|d| d.get_temp::<f64>(key)) {
            if now - clicked_at >= IMMERSIVE_CLICK_DELAY {
                ctx.data_mut(|d| d.remove::<f64>(key));
                app.actions.push(Action::EnterImmersive);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                    IMMERSIVE_CLICK_DELAY - (now - clicked_at),
                ));
            }
        }
    }
    #[cfg(not(feature = "milkdrop"))]
    let _ = (app, response, art, cancel);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "demo")]
    fn queue_occurrences_app(name: &str) -> App {
        let root = std::env::temp_dir().join(format!("spotifast-{name}-{}", std::process::id()));
        let mut app = App::new(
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
        );
        crate::demo::populate(&mut app);
        app
    }

    #[cfg(feature = "demo")]
    #[test]
    fn queue_occurrences_include_queued_copies_in_the_remaining_time() {
        let mut app = queue_occurrences_app("lyrics-queue-occurrences");
        let now = app.now_playing().unwrap();
        let Loadable::Loaded(queue) = &mut app.queue else {
            panic!("demo queue")
        };
        let current = queue.currently_playing.clone().unwrap();
        assert_eq!(current.uri(), now.uri);
        let next = queue.queue[0].clone();
        let expected = u64::from(now.duration_ms.saturating_sub(now.position_ms))
            + 2 * u64::from(current.duration_ms())
            + u64::from(next.duration_ms());
        queue.queue = vec![current.clone(), current, next];
        assert_eq!(next_up_entry(&app).unwrap().name, now.title);
        assert_eq!(queue_time_left(&app, &now), Some(expected));
        app.backend.shutdown();
    }

    #[cfg(feature = "demo")]
    #[test]
    fn queue_occurrences_render_both_copies_and_select_the_second_copy() {
        fn positions(shape: &egui::Shape, title: &str, out: &mut Vec<egui::Pos2>) {
            match shape {
                egui::Shape::Text(text) if text.galley.text() == title => {
                    out.push(text.pos + vec2(5.0, 5.0));
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        positions(shape, title, out);
                    }
                }
                _ => {}
            }
        }
        for fullscreen in [false, true] {
            let mut app = queue_occurrences_app(if fullscreen {
                "lyrics-queue-fullscreen-copies"
            } else {
                "lyrics-queue-card-copies"
            });
            let ctx = egui::Context::default();
            app.attach(&ctx);
            app.backend.set_offline(true);
            app.motion.set(true);
            let now = app.now_playing().unwrap();
            let Loadable::Loaded(queue) = &mut app.queue else {
                panic!("demo queue")
            };
            let current = queue.currently_playing.clone().unwrap();
            let next = queue.queue[0].clone();
            queue.queue = vec![current.clone(), current, next];
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(1024.0, 900.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        if fullscreen {
                            up_next_page(&mut app, ui, ui.max_rect());
                        } else {
                            next_up_card(
                                &mut app,
                                ui,
                                &now,
                                &theme::Palette::dark(),
                                crate::i18n::Locale::English,
                            );
                        }
                    },
                );
                output.textures_delta.clear();
                output
            };
            let output = frame(Vec::new());
            let mut copies = Vec::new();
            for clipped in &output.shapes {
                positions(&clipped.shape, &now.title, &mut copies);
            }
            assert_eq!(
                copies.len(),
                2,
                "both queued copies show (fullscreen={fullscreen})"
            );
            for pressed in [true, false] {
                frame(vec![
                    egui::Event::PointerMoved(copies[1]),
                    egui::Event::PointerButton {
                        pos: copies[1],
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
            assert!(
                app.actions.iter().any(|action| matches!(
                    action,
                    Action::PlayFromRow { context: crate::model::RowContext::Queue, uri, index: 1 }
                        if uri == &now.uri
                )),
                "the second row selects occurrence 1 (fullscreen={fullscreen})"
            );
            app.backend.shutdown();
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn fullscreen_queue_virtualizes_without_truncating_duplicate_occurrences() {
        for reduced in [false, true] {
            let mut app = queue_occurrences_app(if reduced {
                "fullscreen-virtual-queue-reduced"
            } else {
                "fullscreen-virtual-queue-motion"
            });
            let ctx = egui::Context::default();
            app.attach(&ctx);
            app.backend.set_offline(true);
            app.motion.set(reduced);
            crate::motion::apply(&ctx, reduced);
            let now = app.now_playing().unwrap();
            let Loadable::Loaded(queue) = &mut app.queue else {
                panic!("demo queue")
            };
            queue.queue = vec![queue.currently_playing.clone().unwrap(); 512];
            let mut time = 0.0;
            let mut frame = |events| {
                time += 0.2;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(1024.0, 900.0),
                        )),
                        time: Some(time),
                        events,
                        ..Default::default()
                    },
                    |ui| up_next_page(&mut app, ui, ui.max_rect()),
                );
                output.textures_delta.clear();
                let rows: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|clipped| {
                        let egui::Shape::Text(text) = &clipped.shape else {
                            return None;
                        };
                        (text.galley.text() == now.title)
                            .then_some((text.pos + vec2(5.0, 5.0), clipped.clip_rect))
                    })
                    .collect();
                assert!(
                    rows.len() <= 16,
                    "only viewport rows should be built, not {} rows",
                    rows.len()
                );
                rows.into_iter()
                    .filter_map(|(pos, clip)| clip.contains(pos).then_some(pos))
                    .collect::<Vec<_>>()
            };
            for _ in 0..3 {
                assert!(!frame(Vec::new()).is_empty());
            }
            frame(vec![
                egui::Event::PointerMoved(pos2(500.0, 400.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    phase: egui::TouchPhase::Move,
                    delta: vec2(0.0, -100_000.0),
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            let mut tail = Vec::new();
            for _ in 0..5 {
                tail = frame(Vec::new());
                assert!(
                    tail.len() >= 6,
                    "scrolling must not glide duplicates out of view: {} visible rows",
                    tail.len()
                );
            }
            let last = *tail.last().expect("the end of the queue remains reachable");
            for pressed in [true, false] {
                frame(vec![
                    egui::Event::PointerMoved(last),
                    egui::Event::PointerButton {
                        pos: last,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
            assert!(
            app.actions.iter().any(|action| matches!(action,
                Action::PlayFromRow { context: crate::model::RowContext::Queue, uri, index: 511 }
                    if uri == &now.uri
            )),
            "the last duplicate keeps its full-queue index"
        );
            assert_eq!(app.queue.get().unwrap().queue.len(), 512);
            app.backend.shutdown();
        }
    }

    #[cfg(feature = "demo")]
    #[test]
    fn queue_occurrences_do_not_offer_a_timed_peek_during_repeat_one() {
        let mut app = queue_occurrences_app("lyrics-queue-repeat-one");
        let mut now = app.now_playing().unwrap();
        now.position_ms = now.duration_ms.saturating_sub(10_000);
        now.repeat = crate::player::RepeatMode::Off;
        assert!(next_up_due(&now));
        now.repeat = crate::player::RepeatMode::Track;
        assert!(!next_up_due(&now));
        now.repeat = crate::player::RepeatMode::Context;
        assert!(next_up_due(&now));
        now.position_ms = 0;
        assert!(!next_up_due(&now));
        app.backend.shutdown();
    }

    /// The player bar's line changes with the song, lets go in a break, and
    /// says when to look again.
    #[test]
    fn the_player_bar_follows_the_sung_line() {
        use crate::lyrics::Line;
        let ending = |at, end, text: &str| Line {
            end_ms: Some(end),
            ..Line::new(Some(at), text)
        };
        let lyrics = crate::lyrics::Lyrics {
            synced: true,
            lines: vec![
                ending(1_000, 2_000, "One"),
                ending(2_500, 4_000, "Two"),
                Line::new(Some(20_000), "Three"),
            ],
            ..Default::default()
        };
        let at = |ms| super::line_at(&lyrics, ms);
        assert_eq!(at(0), (None, Some(1_000)));
        assert_eq!(at(1_500), (Some("One".into()), Some(1_000)));
        assert_eq!(at(2_500), (Some("Two".into()), Some(4_500)));
        assert_eq!(at(9_000), (None, Some(11_000)), "an instrumental break");
        // Without an end it stays until the next line, or the song's end.
        assert_eq!(at(60_000), (Some("Three".into()), None));
        // LRC files mark a break with a blank line instead.
        let lrc = crate::lyrics::Lyrics {
            synced: true,
            lines: vec![
                Line::new(Some(1_000), "One"),
                Line::new(Some(2_000), ""),
                Line::new(Some(20_000), "Two"),
            ],
            ..Default::default()
        };
        assert_eq!(
            super::line_at(&lrc, 2_500),
            (Some("One".into()), Some(2_500))
        );
        assert_eq!(super::line_at(&lrc, 9_000), (None, Some(11_000)));
    }

    /// Spicy's gear turns 45° and the swap arrows lean a point under the
    /// pointer; other glyphs stay put.
    #[test]
    fn view_controls_nudge_like_spicy() {
        let ctx = egui::Context::default();
        let mut last = (0.0, egui::Vec2::ZERO, 0.0);
        for frame in 0..40 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(f64::from(frame) / 60.0),
                    events: vec![egui::Event::PointerMoved(egui::pos2(20.0, 20.0))],
                    ..Default::default()
                },
                |ui| {
                    let mut gear = (0.0, egui::Vec2::ZERO);
                    let mut swap = (0.0, egui::Vec2::ZERO);
                    let mut other = (0.0, egui::Vec2::ZERO);
                    for (icon, at, out) in [
                        (Icon::Settings, 0.0, &mut gear),
                        (Icon::ArrowLeftRight, 100.0, &mut swap),
                        (Icon::X, 200.0, &mut other),
                    ] {
                        let response = ui.interact(
                            Rect::from_min_size(pos2(at, 0.0), vec2(40.0, 40.0)),
                            egui::Id::unique("nudge").with(at as i32),
                            Sense::click(),
                        );
                        *out = pill_nudge(ui, &response, icon);
                    }
                    last = (gear.0, swap.1, other.0);
                },
            );
            output.textures_delta.clear();
        }
        assert!(
            (last.0 - std::f32::consts::FRAC_PI_4).abs() < 1e-3,
            "{last:?}"
        );
        assert_eq!(last.1, egui::Vec2::ZERO, "the swap button is not hovered");
        assert_eq!(last.2, 0.0);
    }

    /// The Now Playing card takes Spicy's compact sizes: 6% of its width
    /// for the sides (12 to 28) and the words (29.6 to 44.8).
    #[test]
    fn the_lyrics_card_uses_spicys_compact_sizes() {
        let near = |w: f32, side: f32, size: f32| {
            let (s, f) = card_metrics(w);
            assert!(
                (s - side).abs() < 1e-3 && (f - size).abs() < 1e-3,
                "{w}: {s}, {f}"
            );
        };
        near(360.0, 21.6, 29.6);
        near(150.0, 12.0, 29.6);
        near(600.0, 28.0, 36.0);
        near(1000.0, 28.0, 44.8);
        assert_eq!(CARD_TOP, 24.0);
    }

    /// Across the Now Playing panel's widths the card follows Spicy's
    /// clamps, compact and expanded, and the expanded card is never the
    /// smaller of the two.
    #[test]
    fn the_lyrics_card_scales_from_narrow_to_wide_panels() {
        let near = |(a, b): (f32, f32), (x, y): (f32, f32), what: &str| {
            assert!(
                (a - x).abs() < 1e-3 && (b - y).abs() < 1e-3,
                "{what}: {a}, {b}"
            );
        };
        near(card_metrics(220.0), (13.2, 29.6), "compact 220");
        near(card_metrics(360.0), (21.6, 29.6), "compact 360");
        near(card_metrics(640.0), (28.0, 38.4), "compact 640");
        near(expanded_card_metrics(220.0), (17.6, 35.2), "expanded 220");
        near(expanded_card_metrics(360.0), (28.8, 35.2), "expanded 360");
        near(expanded_card_metrics(640.0), (36.0, 48.0), "expanded 640");
        for w in (200..=700).step_by(10) {
            let w = w as f32;
            let (side, size) = card_metrics(w);
            let (wide_side, wide_size) = expanded_card_metrics(w);
            assert!(wide_side >= side && wide_size >= size, "{w}");
            // The words keep at least two thirds of the card.
            assert!(w - 2.0 * side >= w * 0.66, "{w}: {side}");
        }
    }

    /// The card's controls sit flush right in its header, then glide as one
    /// row to the centre of the panel's top, Spicy's expanded header.
    #[test]
    fn the_lyrics_card_controls_glide_to_the_centre() {
        let compact = Rect::from_min_size(pos2(30.0, 500.0), vec2(220.0, 300.0));
        let full = Rect::from_min_size(pos2(14.0, 14.0), vec2(252.0, 860.0));
        let docked = card_controls(compact, full, 0.0);
        assert_eq!(docked[2].right(), compact.right() - 16.0);
        assert_eq!(docked[0].top(), compact.top() + 8.0);
        for pair in docked.windows(2) {
            assert_eq!(pair[1].left() - pair[0].right(), CARD_CONTROL_GAP);
            assert_eq!(pair[0].size(), vec2(38.0, 38.0));
        }
        let centred = card_controls(compact, full, 1.0);
        let row = centred[0].union(centred[2]);
        assert!((row.center().x - full.center().x).abs() < 1e-3, "{row:?}");
        assert_eq!(row.top(), full.top() + 16.0);
        let half = card_controls(compact, full, 0.5);
        assert!(half[0].top() < docked[0].top() && half[0].top() > centred[0].top());
        // Above the compact card's words, which start under its header.
        assert!(compact_card_body(compact).top() >= docked[0].bottom());
    }

    /// The morph eases like Spicy's `cubic-bezier(0.22, 1, 0.36, 1)`: most
    /// of the way there early, landing softly, never overshooting.
    #[test]
    fn the_card_morph_eases_out() {
        assert_eq!(card_morph_ease(0.0), 0.0);
        assert_eq!(card_morph_ease(1.0), 1.0);
        assert!(card_morph_ease(0.3) > 0.6, "{}", card_morph_ease(0.3));
        let mut last = 0.0;
        for i in 1..=100 {
            let y = card_morph_ease(i as f32 / 100.0);
            assert!((last..=1.0).contains(&y), "{i}: {y}");
            last = y;
        }
        assert!(card_swap_ease(0.5) > 0.5);
        const { assert!(CARD_SWAP < CARD_MORPH) };
    }

    /// A morph cut short by reduced motion stays landed when motion returns.
    #[test]
    fn a_zero_length_morph_stays_at_rest() {
        let mut tween = CardTween::at_rest(false);
        tween.step(true, 0.0, 0.0, CARD_MORPH, card_morph_ease);
        assert_eq!(tween.step(true, 0.1, 0.0, 0.0, card_morph_ease), 1.0);
        assert_eq!(tween.step(true, 0.2, 0.0, CARD_MORPH, card_morph_ease), 1.0);
    }

    /// Loading and failure notices start under the expanded card's controls.
    #[test]
    fn an_expanded_notice_clears_the_controls() {
        let full = Rect::from_min_size(pos2(0.0, 40.0), vec2(280.0, 600.0));
        let controls = card_controls(full, full, 1.0);
        assert!(expanded_card_body(full, true).top() >= controls[0].bottom());
        assert_eq!(expanded_card_body(full, false), full);
    }

    /// Reversing mid-morph keeps the value on screen, instead of jumping to
    /// the mirrored ease egui uses for a bool animation.
    #[test]
    fn reversing_the_card_morph_keeps_the_shown_value() {
        let mut tween = CardTween::at_rest(false);
        tween.step(true, 0.0, 0.0, CARD_MORPH, card_morph_ease);
        let mid = tween.step(true, 0.15, 0.0, CARD_MORPH, card_morph_ease);
        let reversed = tween.step(false, 0.15, 0.0, CARD_MORPH, card_morph_ease);
        assert!(
            (reversed - mid).abs() < 1e-5,
            "jumped from {mid} to {reversed}"
        );
        let mirrored = 1.0 - card_morph_ease(1.0 - 0.15 / CARD_MORPH);
        assert!(
            (mid - mirrored).abs() > 0.05,
            "the ease is asymmetric, so a mirrored reverse would jump: {mid} vs {mirrored}"
        );
        let later = tween.step(false, 0.20, 0.0, CARD_MORPH, card_morph_ease);
        assert!(
            later < reversed,
            "collapse continues from {reversed} to {later}"
        );
        assert_eq!(
            tween.step(false, 1.0, 0.0, CARD_MORPH, card_morph_ease),
            0.0
        );
        let mut started = CardTween::at_rest(false);
        let first = started.step(true, 1.0, 1.0 / 60.0, CARD_MORPH, card_morph_ease);
        assert!(first > 0.0, "the morph starts on the frame it is asked for");
        assert_eq!(
            CardTween::at_rest(true).shown(0.0, 0.0, card_morph_ease),
            1.0
        );
    }

    /// Copy stats: Spicy's one sentence, with where the lyrics came from.
    #[test]
    fn load_stats_copy_like_spicys() {
        let stats = |from_cache: bool| crate::app::LyricsLoadStats {
            headline: std::time::Duration::from_millis(342),
            read: std::time::Duration::from_millis(342),
            from_cache,
            stale: false,
        };
        let locale = crate::i18n::Locale::English;
        assert_eq!(
            load_stats_copy(&stats(true), "Provided by LRCLIB", locale),
            "RustiSpot loaded these lyrics in 342ms from the cache."
        );
        assert_eq!(
            load_stats_copy(&stats(false), "Provided by LRCLIB", locale),
            "RustiSpot loaded these lyrics in 342ms. Provided by LRCLIB."
        );
    }

    /// Spicy's load stats wording: whole milliseconds, `<1` under one, and
    /// `· from cache` only for an answer the cache supplied.
    #[test]
    fn load_stats_read_like_spicys() {
        let line = |micros: u64, from_cache: bool| {
            load_stats_line(
                crate::i18n::Locale::English,
                std::time::Duration::from_micros(micros),
                from_cache,
            )
        };
        assert_eq!(line(4_400, true), "Loaded in 4ms · from cache");
        assert_eq!(line(400, true), "Loaded in <1ms · from cache");
        assert_eq!(line(341_600, false), "Loaded in 342ms");
        assert_eq!(line(2_500_000, false), "Loaded in 2500ms");
    }

    #[test]
    fn credit_links_show_keyboard_focus_and_open_the_trusted_profile() {
        use crate::lyrics::{Attribution, Credit};
        let url = "https://spicylyrics.org/uid/123";
        let person = |name: &str, url: &str| Credit {
            name: name.into(),
            url: Some(url.into()),
        };
        for refined in [false, true] {
            let ctx = egui::Context::default();
            let lyrics = Lyrics {
                attribution: Some(Attribution {
                    source: "spicy_lyrics".into(),
                    maker: Some(person("maker", "https://example.org/uid/123")),
                    uploader: Some(person("uploader", url)),
                }),
                ..Default::default()
            };
            let frame = |key: Option<egui::Key>| {
                let events = key
                    .into_iter()
                    .map(|key| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .collect();
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        attribution(
                            ui,
                            &lyrics,
                            &theme::Palette::dark(),
                            crate::i18n::Locale::English,
                            false,
                            refined,
                            false,
                            None,
                            CreditRows::All,
                        );
                    },
                );
                output.textures_delta.clear();
                output
            };
            let _ = frame(None);
            let _ = frame(Some(egui::Key::Tab));
            let focused = frame(None);
            let id = ctx
                .memory(|m| m.focused())
                .expect("Tab reaches the profile");
            // The registered hit area can be wider than the painted button.
            let center = ctx.read_response(id).unwrap().rect.center();
            assert!(
                focused.shapes.iter().any(|s| matches!(&s.shape,
                    egui::Shape::Rect(r) if r.rect.contains(center)
                        && r.stroke_kind == egui::StrokeKind::Outside
                )),
                "missing focus ring, refined={refined}"
            );
            let activated = frame(Some(egui::Key::Enter));
            let opened: Vec<_> = activated
                .platform_output
                .commands
                .iter()
                .filter_map(|command| match command {
                    egui::OutputCommand::OpenUrl(target) => Some(target.url.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(opened, [url]);
        }
    }

    /// Spicy's community credits: the maker then the uploader, and an
    /// uploader alone credited as the maker. Only https profiles open.
    #[test]
    fn community_credits_follow_spicys_rule() {
        use crate::lyrics::{Attribution, Credit};
        let person = |name: &str, url: Option<&str>| Credit {
            name: name.into(),
            url: url.map(str::to_owned),
        };
        let roles = |attribution: &Attribution| {
            credited_people(attribution)
                .into_iter()
                .map(|(role, credit)| (role, credit.name.clone()))
                .collect::<Vec<_>>()
        };
        let both = Attribution {
            source: "spicy_lyrics".into(),
            maker: Some(person("maker", None)),
            uploader: Some(person("uploader", None)),
        };
        assert_eq!(
            roles(&both),
            [
                (Credited::Maker, "maker".to_owned()),
                (Credited::Uploader, "uploader".to_owned())
            ]
        );
        let uploader_only = Attribution {
            maker: None,
            ..both.clone()
        };
        assert_eq!(
            roles(&uploader_only),
            [(Credited::Maker, "uploader".to_owned())]
        );
        assert!(roles(&Attribution::default()).is_empty());
        assert_eq!(
            both.profile_link(&person("a", Some("https://spicylyrics.org/uid/123"))),
            Some("https://spicylyrics.org/uid/123")
        );
        assert_eq!(
            both.profile_link(&person("a", Some("http://example.com"))),
            None
        );
        assert_eq!(
            both.profile_link(&person("a", Some("javascript:alert(1)"))),
            None
        );
    }

    #[test]
    fn full_screen_dims_its_controls_away_from_the_player() {
        assert_eq!(chrome_level(true), 1.0);
        assert_eq!(chrome_level(false), CHROME_DIM);
    }

    /// The Lyrics page's view pill, as Spicy's page: hidden at rest, 0.7
    /// over the words, whole over the pill or while held.
    #[test]
    fn the_page_pill_hides_at_rest_and_shows_on_hover() {
        let body = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 800.0));
        let pill = Rect::from_min_size(pos2(400.0, 12.0), vec2(160.0, 44.0));
        assert_eq!(page_pill_target(None, body, pill, false), 0.0);
        assert_eq!(
            page_pill_target(Some(pos2(900.0, 300.0)), body, pill, false),
            0.0,
            "outside the words"
        );
        assert_eq!(
            page_pill_target(Some(pos2(200.0, 300.0)), body, pill, false),
            0.7
        );
        assert_eq!(
            page_pill_target(Some(pos2(450.0, 30.0)), body, pill, false),
            1.0
        );
        assert_eq!(
            page_pill_target(None, body, pill, true),
            1.0,
            "focus or menu"
        );
    }

    /// The Lyrics view's switch rests dimmed, never hidden, and shows whole
    /// under the pointer or with keyboard focus.
    #[test]
    fn the_card_switch_rests_dimmed_and_shows_whole_in_use() {
        let pill = Rect::from_min_size(pos2(500.0, 700.0), vec2(82.0, 44.0));
        assert_eq!(card_switch_target(None, pill, false), 0.65);
        assert_eq!(
            card_switch_target(Some(pos2(200.0, 300.0)), pill, false),
            0.65,
            "the pointer over the words leaves it dim"
        );
        assert_eq!(
            card_switch_target(Some(pill.center()), pill, false),
            1.0,
            "hover"
        );
        assert_eq!(card_switch_target(None, pill, true), 1.0, "focus");
    }

    /// Reduce Motion takes the page pill to its target at once; without it
    /// the pill is still on its way after a frame.
    #[test]
    fn the_page_pill_does_not_fade_under_reduced_motion() {
        for reduced in [true, false] {
            let ctx = egui::Context::default();
            crate::motion::apply(&ctx, reduced);
            let body = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 800.0));
            let mut shown = 0.0;
            for (frame, events) in [
                vec![],
                vec![egui::Event::PointerMoved(pos2(200.0, 300.0))],
                vec![],
            ]
            .into_iter()
            .enumerate()
            {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        time: Some(frame as f64 / 60.0),
                        events,
                        ..Default::default()
                    },
                    |ui| shown = page_pill_shown(ui, body),
                );
                output.textures_delta.clear();
                if frame == 0 {
                    assert_eq!(shown, 0.0);
                }
            }
            if reduced {
                assert_eq!(shown, 0.7);
            } else {
                assert!(shown > 0.0 && shown < 0.7, "{shown}");
            }
        }
    }

    #[test]
    fn a_held_view_control_eases_to_95_percent() {
        assert_eq!(pill_scale(0.0), 1.0);
        assert!((pill_scale(1.0) - PILL_PRESSED).abs() < 1e-4);
        assert!(
            pill_scale(0.3) < 0.962,
            "Spicy's ease-out front-loads the press"
        );
        let mut last = 1.0;
        for step in 1..=10 {
            let scale = pill_scale(step as f32 / 10.0);
            assert!(scale <= last, "it only shrinks as the press goes in");
            last = scale;
        }
    }

    /// The Now Playing panel's corners step in as Spotify's do: the panel,
    /// then its cards and the cover, then row thumbnails (roadmap 7.20).
    #[test]
    fn panel_corners_step_in_from_the_panel_to_its_rows() {
        const {
            assert!(super::super::THUMB_RADIUS < super::super::INNER_CARD_RADIUS);
            assert!(super::super::INNER_CARD_RADIUS <= super::super::CARD_RADIUS);
        }
        assert_eq!(super::super::INNER_CARD_RADIUS, 8.0);
        assert_eq!(super::super::THUMB_RADIUS, 4.0);
    }

    /// The artist heading's fade stops at the picture's rounded corners:
    /// nothing of it reaches the square corner outside them, it is full at
    /// the top and gone at the bottom, and its bottom stays square where the
    /// picture meets the words.
    #[test]
    fn the_heading_fade_keeps_inside_the_pictures_corners() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 64.0));
        let top = Color32::from_black_alpha(140);
        let mesh = top_fade_mesh(rect, 8.0, top);
        assert!(!mesh.vertices.is_empty());
        for vertex in &mesh.vertices {
            assert!(rect.expand(0.01).contains(vertex.pos), "{:?}", vertex.pos);
            // Within a top corner's square, a point is inside the arc.
            for centre in [
                pos2(rect.left() + 8.0, rect.top() + 8.0),
                pos2(rect.right() - 8.0, rect.top() + 8.0),
            ] {
                let in_corner = (vertex.pos.x - centre.x).abs() <= 8.0
                    && vertex.pos.y < centre.y
                    && ((vertex.pos.x < centre.x) == (centre.x < rect.center().x));
                if in_corner {
                    assert!(vertex.pos.distance(centre) <= 8.0 + 0.01);
                }
            }
        }
        assert!(
            !mesh
                .vertices
                .iter()
                .any(|vertex| vertex.pos == rect.left_top() || vertex.pos == rect.right_top())
        );
        assert!(
            mesh.vertices
                .iter()
                .any(|vertex| vertex.pos == rect.left_bottom())
        );
        assert!(
            mesh.vertices
                .iter()
                .any(|vertex| vertex.pos == rect.right_bottom())
        );
        let at_top = mesh
            .vertices
            .iter()
            .find(|vertex| (vertex.pos.y - rect.top()).abs() < 0.01)
            .expect("a point on the top edge");
        assert!(
            at_top.color.a().abs_diff(top.a()) <= 1,
            "{:?}",
            at_top.color
        );
        for vertex in mesh.vertices.iter().filter(|v| v.pos.y == rect.bottom()) {
            assert_eq!(vertex.color.a(), 0);
        }
        // Every triangle points at a vertex there is.
        assert_eq!(mesh.indices.len() % 3, 0);
        assert!(
            mesh.indices
                .iter()
                .all(|&index| (index as usize) < mesh.vertices.len())
        );
    }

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

    /// A click on a Canvas waits out the double-click window, then shows the
    /// loop alone; a double click plays or pauses without turning it over,
    /// and a triple click does no more; a press elsewhere or a long absence
    /// drops a waiting click; a new song or one without a Canvas starts with
    /// its words.
    #[test]
    fn a_click_expands_the_canvas_and_a_double_click_plays() {
        let ctx = egui::Context::default();
        let key = egui::Id::unique("canvas-expand-test");
        let rect = Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 200.0));
        let at = rect.center();
        let away = pos2(400.0, 400.0);
        let click = |pos: egui::Pos2| {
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
        let mut actions = Vec::new();
        // One frame: the expansion, the click area, and whether the area
        // was drawn (a view the listener has left draws nothing).
        let frame = |actions: &mut Vec<Action>,
                     time: f64,
                     events: Vec<egui::Event>,
                     ready: bool,
                     track: &str,
                     drawn: bool| {
            let mut grow = 0.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    grow = canvas_expansion(false, ui.ctx(), key, ready, track);
                    if drawn {
                        let response = ui.interact(rect, key.with("hit"), Sense::click());
                        canvas_click(actions, &[&response], key);
                    }
                },
            );
            output.textures_delta.clear();
            grow
        };
        let a = &mut actions;
        frame(
            a,
            0.0,
            vec![egui::Event::PointerMoved(at)],
            true,
            "one",
            true,
        );
        frame(a, 1.0, click(at), true, "one", true);
        assert_eq!(
            frame(a, 1.1, vec![], true, "one", true),
            0.0,
            "a click waits for a second"
        );
        frame(a, 1.5, vec![], true, "one", true);
        frame(a, 1.51, vec![], true, "one", true);
        let midway = frame(a, 1.7, vec![], true, "one", true);
        assert!(midway > 0.0 && midway < 1.0);
        assert_eq!(
            frame(a, 2.5, vec![], true, "one", true),
            1.0,
            "then the loop has the view"
        );
        frame(a, 5.0, click(at), true, "one", true);
        frame(a, 5.1, click(at), true, "one", true);
        frame(a, 5.2, click(at), true, "one", true);
        assert_eq!(
            frame(a, 6.0, vec![], true, "one", true),
            1.0,
            "a double or triple click leaves it"
        );
        frame(a, 6.1, vec![], true, "one", true);
        assert_eq!(
            frame(a, 6.6, vec![], true, "one", true),
            1.0,
            "a triple click cannot toggle expansion on a later frame"
        );
        assert!(matches!(a.as_slice(), [Action::TogglePlay]));
        frame(a, 8.0, click(at), true, "one", true);
        frame(a, 8.1, click(away), true, "one", true);
        assert_eq!(frame(a, 8.5, vec![], true, "one", true), 1.0);
        frame(a, 9.0, vec![], true, "one", true);
        assert_eq!(
            frame(a, 9.5, vec![], true, "one", true),
            1.0,
            "a press elsewhere drops a click"
        );
        assert!(matches!(a.as_slice(), [Action::TogglePlay]));
        frame(a, 11.0, click(at), true, "one", true);
        frame(a, 13.0, vec![], true, "one", false);
        frame(a, 20.0, vec![], true, "one", true);
        assert_eq!(
            frame(a, 21.0, vec![], true, "one", true),
            1.0,
            "a stale click is dropped"
        );
        assert_eq!(
            frame(a, 22.0, vec![], true, "two", true),
            0.0,
            "a new song starts with words"
        );
        frame(a, 23.0, click(at), true, "two", true);
        frame(a, 23.5, vec![], true, "two", true);
        frame(a, 24.0, vec![], true, "two", true);
        assert_eq!(frame(a, 24.5, vec![], true, "two", true), 1.0);
        frame(a, 26.0, click(at), true, "two", true);
        frame(a, 26.5, vec![], true, "two", true);
        frame(a, 27.0, vec![], true, "two", true);
        assert_eq!(
            frame(a, 27.5, vec![], true, "two", true),
            0.0,
            "another single click restores the words"
        );
        ctx.data_mut(|d| d.insert_temp(key.with("on"), true));
        frame(a, 28.0, vec![], true, "two", true);
        assert_eq!(frame(a, 28.5, vec![], true, "two", true), 1.0);
        assert_eq!(
            frame(a, 29.0, vec![], false, "two", true),
            0.0,
            "no Canvas, no expansion"
        );
    }

    #[test]
    fn canvas_buttons_have_accessible_names_and_keyboard_activation() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let key = egui::Id::unique("canvas-keyboard-test");
        let hit = key.with("hit");
        let mut actions = Vec::new();
        let mut render = |time, key_pressed: Option<egui::Key>| {
            let events = key_pressed
                .map(|key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                })
                .into_iter()
                .collect();
            let mut grow = 0.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    grow = canvas_expansion(true, ui.ctx(), key, true, "one");
                    let response = canvas_accessible(
                        ui.interact(
                            Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 200.0)),
                            hit,
                            Sense::click(),
                        ),
                        key,
                        crate::i18n::Locale::English,
                    );
                    if time == 0.0 {
                        response.request_focus();
                    }
                    canvas_click(&mut actions, &[&response], key);
                },
            );
            output.textures_delta.clear();
            (grow, output.platform_output.accesskit_update.unwrap())
        };
        let (_, tree) = render(0.0, None);
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Button && node.label() == Some("Expand Canvas")
        }));
        render(1.0, Some(egui::Key::Enter));
        render(1.5, None);
        let (grow, tree) = render(2.0, None);
        assert_eq!(grow, 1.0);
        assert!(tree.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Button && node.label() == Some("Collapse Canvas")
        }));
        render(3.0, Some(egui::Key::Space));
        render(3.5, None);
        assert_eq!(render(4.0, None).0, 0.0);
        assert!(actions.is_empty());
    }

    #[test]
    fn reduced_motion_settles_canvas_expansion_and_collapse_at_once() {
        let ctx = egui::Context::default();
        let key = egui::Id::unique("canvas-reduced-test");
        let mut shown = Vec::new();
        for (time, on, reduced) in [
            (0.0, false, false),
            (0.05, true, false),
            (0.1, true, true),
            (0.15, false, true),
        ] {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ui| {
                    ui.ctx().data_mut(|d| d.insert_temp(key.with("on"), on));
                    shown.push(canvas_expansion(reduced, ui.ctx(), key, true, "one"));
                },
            );
            output.textures_delta.clear();
        }
        assert_eq!(shown[0], 0.0);
        assert!(shown[1] > 0.0 && shown[1] < 1.0);
        assert_eq!(&shown[2..], [1.0, 0.0]);
    }

    #[test]
    fn reduced_motion_ends_an_arrival_already_under_way() {
        let ctx = egui::Context::default();
        let key = egui::Id::unique("arrival-test");
        let mut shown = Vec::new();
        for (frame, (uri, reduced)) in [("a", false), ("b", false), ("b", true)]
            .into_iter()
            .enumerate()
        {
            let input = egui::RawInput {
                time: Some(frame as f64 * 0.05),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let arrival = Arrival::begin(ui, key, uri, reduced);
                shown.push(arrival.shown());
                arrival.end(ui);
            });
            output.textures_delta.clear();
        }
        assert!(shown[1] < 1.0, "the new song starts arriving");
        assert_eq!(shown[2], 1.0, "reduced motion shows it whole at once");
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
