//! One lyrics view: the timeline, its layout, the animator and the scroll,
//! kept between frames, and painted on the graphics card. A port of Spicy
//! Lyrics Mobile's `LyricsView`.

use std::hash::{Hash as _, Hasher as _};
use std::sync::{Arc, Mutex};

use egui::emath::TSTransform;
use egui::{Rect, Sense, pos2, vec2};

use super::animator::{self, Animator, Config, LineAnim, State};
use super::bloom;
use super::clock::Clock;
use super::gpu::{Batch, Fill};
use super::layout::{self, LineLayout, Metrics};
use super::motion::{Bezier, Ease, Tween};
use super::scroll::{self, Manager, Motion, Policy, Ripple, Timed};
use super::timeline::{self, BuildOptions, Kind, Timeline};
use crate::app::App;
use crate::lyrics::Lyrics;
use crate::model::Action;
use crate::theme::{self, Icon};

/// Where the line being sung sits.
#[derive(Clone, Copy, Debug)]
pub enum Anchor {
    /// Its centre this far above the middle; the first line never rests
    /// above `rest_top` of the height.
    Center { lift: f32, rest_top: f32 },
    /// Its top this far below the view's top.
    Top(f32),
}

/// How far down the view Current line at the top holds the sung line, clear
/// of the edge fade.
const LINE_AT_TOP: f32 = 0.2;

/// How long the words and springs take to settle once the song time stops
/// moving them.
const SETTLE_S: f64 = 2.5;

/// Whether the playing song moves nothing in these lyrics at `time`: words
/// without timing that do not scroll along, or a song whose last line has
/// been sung and has settled.
fn song_done(kind: Kind, scrolls_along: bool, time: f64, last_end: f64) -> bool {
    if kind == Kind::Static {
        !scrolls_along
    } else {
        time > last_end + SETTLE_S * 1000.0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// The lead lines' size, Lyrics Size included.
    pub font: f32,
    pub pad_left: f32,
    pub pad_right: f32,
    /// The part of `pad_right` that lies inside a line's own box: the words
    /// keep clear of it, the hover box covers it.
    pub line_end_pad: f32,
    pub anchor: Anchor,
    /// The edge fade: transparent for `.0` points, opaque from `.1`.
    pub mask: (f32, f32),
    /// Room kept clear under the words, for pinned credits.
    pub foot: f32,
    /// Fade Away Previous Lines applies here.
    pub minimal: bool,
    /// Whether the wheel scrolls the words. The Now Playing card leaves it
    /// to the panel, which scrolls past the card.
    pub wheel: bool,
}

struct Stage {
    key: u64,
    /// What `key` was hashed from: the lyrics themselves (held so its address
    /// cannot be reused while the stage lives), the track, and the options.
    /// While all three match, the key is reused instead of hashing every
    /// line again.
    key_src: Option<Arc<Lyrics>>,
    key_uri: String,
    key_opts: u64,
    layout_key: u64,
    /// Scratch for the joined line text `layout` builds per relayout.
    layout_scratch: String,
    timeline: Timeline,
    layouts: Vec<LineLayout>,
    /// Bloom's per-line sweep geometry, kept with the layout so it is not
    /// rebuilt for every line on every frame.
    sweeps: Vec<Option<animator::Sweep>>,
    animator: Animator,
    policy: Policy,
    manager: Manager,
    ripple: Ripple,
    anims: Vec<LineAnim>,
    offsets: Vec<f32>,
    settled: Vec<f32>,
    tops: Vec<f32>,
    heights: Vec<f32>,
    footer: f32,
    center: f32,
    last_time: f64,
    still_since: f64,
    atlas_fill: f32,
    atlas_size: [usize; 2],
    text_options: Option<egui::epaint::text::TextOptions>,
    rippling: bool,
    /// The playhead the words are drawn at, steered by the player's reports.
    clock: Clock,
    /// The line last held under the pointer, and how far it has dipped.
    press_line: Option<usize>,
    press: f32,
}

/// How far a line under a held button dips, the way a button does; from
/// BitChord's lyric rows. It tells a click that will seek from a drag that
/// will scroll before the button comes up.
const PRESSED_SCALE: f32 = 0.96;
/// How quickly the dip follows the button, in seconds.
const PRESS_EASE_S: f32 = 0.08;

/// The part of the key that comes from the view's options and the style
/// config, hashed on its own so the stage can tell an options change apart
/// from a lyrics change without hashing every line again.
fn options_key(options: &BuildOptions, config: &Config) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (
        options.bloom,
        options.minimal,
        options.merge as u8,
        options.pace,
        options.notes,
        options.romanized,
        options.split_backing,
        options.alternate,
    )
        .hash(&mut hasher);
    (
        config.background_pop,
        config.keep_overlapping,
        config.blur,
        config.glow,
    )
        .hash(&mut hasher);
    hasher.finish()
}

fn lyrics_key(lyrics: &Lyrics, uri: &str, options: &BuildOptions, config: &Config) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    uri.hash(&mut hasher);
    lyrics.synced.hash(&mut hasher);
    // Include every syllable, backing part, alignment and translation.
    // Corrected timings can arrive with exactly the same line text.
    lyrics.lines.hash(&mut hasher);
    options_key(options, config).hash(&mut hasher);
    hasher.finish()
}

/// Where the words are, in lyric time, at the player's `position_ms` with
/// `offset_ms` applied (positive shows them earlier). Negative while a
/// negative offset still holds the words at the start: the clock runs on
/// this, so it keeps pace through the hold instead of creeping ahead of zero
/// and snapping back, and only what it returns is clamped to the start.
fn lyric_time(position_ms: u32, offset_ms: i32) -> f64 {
    f64::from(position_ms) + f64::from(offset_ms)
}

/// The player position that plays a line starting at `line_start` (lyric
/// time), so a tapped line lands on itself whatever the offset; with
/// `early`, 300 ms before it so its fade finishes on time.
fn seek_target(line_start: f64, offset_ms: i32, early: bool) -> u32 {
    let lead = if early { 300.0 } else { 0.0 };
    (line_start - f64::from(offset_ms) - lead).clamp(0.0, f64::from(u32::MAX)) as u32
}

/// Adjacent distinct lead entrance, expressed in player time. Compare
/// compensated targets so a second press advances during the fade-in.
fn adjacent_line(
    lines: &[timeline::TLine],
    position: u32,
    offset: i32,
    early: bool,
    forward: bool,
) -> Option<u32> {
    let targets = lines
        .iter()
        .filter(|line| !line.is_background() && !line.is_interlude())
        .filter_map(|line| line.words.first())
        .map(|first| seek_target(first.start, offset, early));
    if forward {
        targets.filter(|&at| at > position).min()
    } else {
        targets.filter(|&at| at < position).max()
    }
}

fn boosted_scale(scale: f32, boost: f32) -> f32 {
    if scale > 1.0 {
        1.0 + (scale - 1.0) * boost
    } else {
        scale
    }
}

fn boosted_lift(y: f32, boost: f32) -> f32 {
    if y < 0.0 { y * boost } else { y }
}

fn scale_about(pivot: egui::Pos2, scale: f32) -> TSTransform {
    TSTransform::new(pivot.to_vec2() * (1.0 - scale), scale)
}

fn shift(x: f32, y: f32) -> TSTransform {
    TSTransform::from_translation(vec2(x, y))
}

/// Whether this frame must measure the words again. The cache holds until
/// the column or type changes, or egui rebuilds its font atlas under the
/// galleys (see `atlas_rebuilt`).
fn needs_layout(cached: u64, requested: u64, atlas_reset: bool) -> bool {
    cached == 0 || cached != requested || atlas_reset
}

/// Whether egui started a new font atlas since the last frame. New text
/// options (a theme switch changes how coverage turns into alpha) give a
/// fresh atlas of the same size whose fill can match the old one's.
fn atlas_rebuilt<T: PartialEq>(
    (old_size, old_fill, old_options): ([usize; 2], f32, Option<&T>),
    (size, fill, options): ([usize; 2], f32, &T),
) -> bool {
    size != old_size || fill + 0.0001 < old_fill || old_options.is_some_and(|old| old != options)
}

/// Where a syllable grows from: the first of a split word from its right
/// edge, the last from its left, the rest and whole words from the middle.
fn anchor(glued_before: bool, glued_after: bool, rtl: bool) -> f32 {
    let ltr = if glued_after && !glued_before {
        1.0
    } else if glued_before && !glued_after {
        0.0
    } else {
        0.5
    };
    if rtl { 1.0 - ltr } else { ltr }
}

/// The colour a line not being sung is painted in: its own shadow, blurred
/// by its distance from the line being sung.
fn inactive_alpha(config: &Config, anim: &LineAnim, background: bool, dim: f32) -> f32 {
    let alpha = if config.bloom {
        let (dim, bright) = if background {
            (config.background_dim(), config.background_bright())
        } else {
            (dim, config.bright())
        };
        dim + (bright - dim) * anim.lit
    } else if background {
        if anim.state == State::NotSung {
            config.background_dim()
        } else {
            config.background_bright()
        }
    } else if anim.state == State::NotSung {
        dim
    } else {
        config.bright()
    };
    (alpha * anim.opacity).clamp(0.0, 1.0)
}

/// How long the hover box and a hovered line's unblur take to fade, as
/// Spicy's `opacity .25s ease`.
const HOVER_FADE_MS: u32 = 250;
/// How long the hover box takes to grow in, as Spicy's `scale .4s`.
const HOVER_GROW_MS: u32 = 400;

/// A hovered line's alpha: an inactive line comes up to the lit one,
/// unblurred, as Spicy's `.line.NotSung:hover` and `.line.Sung:hover`
/// lift theirs to full opacity. `hover` is how far the hover has come in.
fn hovered_alpha(alpha: f32, lit: f32, hover: f32) -> f32 {
    alpha + (lit - alpha).max(0.0) * hover.clamp(0.0, 1.0)
}

/// The hover box over a line's full row, including a duet's inset: Spicy
/// keeps `.line` full width and only pads the words.
fn hover_row_full(rect: Rect, look: &Look, layout: &LineLayout, top: f32) -> Rect {
    let width = (rect.width() - look.pad_left - look.pad_right + look.line_end_pad).max(1.0);
    hover_row_in(rect, look.pad_left, width, layout.height, top)
}

/// The row a line's hover box covers at rest, Spicy's `.line::before`: the
/// line's whole row (`width: calc(100% + .5cqw)`, moved `.5cqw` back) and
/// its height with `.85cqw` above and below, where `cqw` is a hundredth of
/// the lyrics' width. `top` is where the line is drawn, `left` and
/// `width` the row inside `rect`.
fn hover_row_in(rect: Rect, left: f32, width: f32, height: f32, top: f32) -> Rect {
    let cqw = rect.width() / 100.0;
    Rect::from_min_size(
        pos2(rect.left() + left - 0.5 * cqw, top - 0.85 * cqw),
        vec2(width + 0.5 * cqw, height + 1.7 * cqw),
    )
}

/// The row under `pointer_y`, out of `(index, top, height)` rows. Spicy's
/// `:hover` includes the box drawn `reach` past a line's words, so the gap
/// between two lines belongs to the nearer one.
fn row_at(
    pointer_y: f32,
    reach: f32,
    rows: impl Iterator<Item = (usize, f32, f32)>,
) -> Option<usize> {
    rows.filter(|&(_, top, height)| pointer_y >= top - reach && pointer_y <= top + height + reach)
        // The row holding the pointer wins; in a gap, the nearer edge does.
        .min_by(|a, b| {
            let away = |(_, top, height): (usize, f32, f32)| {
                (top - pointer_y).max(pointer_y - (top + height)).max(0.0)
            };
            away(*a).total_cmp(&away(*b))
        })
        .map(|(index, ..)| index)
}

/// Spicy's hover box scale easing: the stops of its `linear(...)` curve.
const HOVER_GROW_STOPS: &[(f32, f32)] = &[
    (0.0, 0.0),
    (0.01, 0.013),
    (0.022, 0.051),
    (0.098, 0.404),
    (0.126, 0.51),
    (0.155, 0.602),
    (0.187, 0.683),
    (0.222, 0.754),
    (0.26, 0.813),
    (0.302, 0.861),
    (0.348, 0.9),
    (0.4, 0.931),
    (0.527, 0.972),
    (0.702, 0.992),
    (1.0, 1.0),
];

/// CSS's `ease`, Spicy's hover fade.
const CSS_EASE: Bezier = Bezier(0.25, 0.1, 0.25, 1.0);

/// One line's hover fade or grow, 0..1 toward `on`, run as a CSS
/// transition: when the goal flips it starts again from where it is.
fn hover_tween(
    ctx: &egui::Context,
    id: egui::Id,
    on: bool,
    ms: u32,
    ease: Ease,
    fps_cap: Option<u32>,
) -> f32 {
    let now = ctx.input(|input| input.time);
    let mut tween = ctx
        .data(|d| d.get_temp::<Tween>(id))
        .unwrap_or_else(|| Tween::new(0.0));
    let goal = if on { 1.0 } else { 0.0 };
    if tween.target() != goal {
        tween.animate_to(goal, now, ms, 0, ease);
        ctx.data_mut(|d| d.insert_temp(id, tween));
    }
    if tween.running(now) {
        super::frame::request(ctx, fps_cap, std::time::Duration::ZERO);
    }
    tween.value(now)
}

/// Spicy's hover box (`Mixed.css`, `.line::before`): a white tint at a
/// tenth with 16 px corners, growing from 90% to 105% of its row as it
/// comes in. Returns the box, its corner radius and its white alpha for
/// the fade `lit` and the grow `grow`, both 0..1.
fn hover_box(rest: Rect, lit: f32, grow: f32) -> (Rect, u8, u8) {
    let scale = 0.9 + 0.15 * grow;
    let shown = Rect::from_center_size(rest.center(), rest.size() * scale);
    let radius = 16.0_f32.min(shown.height() / 2.0);
    let alpha = (255.0 * 0.1 * lit.clamp(0.0, 1.0)).round() as u8;
    (shown, radius.round() as u8, alpha)
}

/// An inactive run's fill and shadow for a blur in points: crisp when it
/// would barely blur, else only the shadow, as the reference draws it.
fn shadow_only(alpha: f32, blur: f32) -> (Fill, Option<(f32, f32)>) {
    if blur < 0.4 {
        (Fill::Solid(alpha), None)
    } else {
        (Fill::None, Some((alpha, blur)))
    }
}

/// The horizontal wipe's fill across a word `full` points wide, for a
/// piece starting `start` into it.
fn wipe(position: f32, full: f32, start: f32, bright: f32, dim: f32, rtl: bool, fade: f32) -> Fill {
    let full = full.max(1.0);
    let (lo, hi) = if fade > 0.0 {
        bloom::wipe_stops(position, full, fade)
    } else {
        (position / 100.0, (position + 20.0) / 100.0)
    };
    let (lo, hi, left, right) = if rtl {
        (1.0 - hi, 1.0 - lo, dim, bright)
    } else {
        (lo, hi, bright, dim)
    };
    Fill::Wipe {
        along: start,
        lo: lo * full,
        hi: hi * full,
        left,
        right,
        vertical: false,
    }
}

pub struct Shown {
    /// The credits' rectangle, for the caller to draw them in.
    pub footer: Option<Rect>,
    pub finished: bool,
}

/// Whether the lyrics' credits show: by choice, or because the source asks.
pub fn credits_visible(app: &App, lyrics: &Lyrics) -> bool {
    app.settings.lyrics_show_credits
        || lyrics
            .attribution
            .as_ref()
            .is_some_and(|credit| credit.requires_credit())
}

#[allow(clippy::too_many_lines)]
pub fn show(
    app: &mut App,
    ui: &mut egui::Ui,
    rect: Rect,
    id: &str,
    lyrics: &Arc<Lyrics>,
    mut look: Look,
) -> Shown {
    // Borrow this frame's now-playing from the cache; only fall back to an
    // owned one when the cache is empty.
    let mut now_owned = None;
    let Some(now) = app.frame_now_or_owned(&mut now_owned) else {
        return Shown {
            footer: None,
            finished: false,
        };
    };
    // Read once: `now` must not be borrowed past the seek action below.
    let playing = now.playing;
    let settings = &app.settings;
    let low = settings.lyrics_low_performance;
    let fps_cap = super::frame::cap(settings);
    let hover_highlight = settings.lyrics_hover_highlight;
    let scroll_to_active = settings.lyrics_scroll_to_active;
    let bloom_style = settings.lyrics_style == crate::settings::LyricsStyle::Bloom;
    let minimal = look.minimal && settings.lyrics_minimal_mode;
    if settings.lyrics_line_at_top
        && let Anchor::Center { .. } = look.anchor
    {
        look.anchor = Anchor::Top(rect.height() * LINE_AT_TOP);
    }
    let config = Config {
        bloom: bloom_style,
        minimal,
        blur: settings.lyrics_distance_blur && !low,
        glow: settings.lyrics_glow && !low,
        background_pop: settings.lyrics_background_pop,
        keep_overlapping: settings.lyrics_keep_overlapping_lines,
        pace: settings.lyrics_syllable_pace,
    };
    let options = BuildOptions {
        bloom: bloom_style,
        minimal,
        merge: settings.lyrics_syllable_merge,
        pace: settings.lyrics_syllable_pace,
        notes: settings.lyrics_show_translations,
        romanized: settings.lyrics_show_translations
            && settings.lyrics_romanization_display
                == crate::settings::RomanizationDisplay::Replace,
        split_backing: settings.lyrics_bracket_vocals,
        alternate: settings.lyrics_alternate_sides,
    };
    let static_scroll = settings.lyrics_static_scroll == crate::settings::StaticScroll::Basic;
    let system_font = settings.lyrics_system_font;
    let boost = if settings.lyrics_original_word_motion {
        1.0
    } else {
        1.25
    };
    let seek_early = settings.lyrics_seek_fade_compensation;
    let smooth = settings.lyrics_smooth_scroll;
    let reduced_motion = app.motion.reduced();
    let early = f64::from(settings.lyrics_early_scroll_ms);
    let handover = settings.lyrics_line_motion == crate::settings::LineMotion::Handover;
    let wide_duet = settings.lyrics_duet_padding;
    let offset_ms = settings.lyrics_offset_ms + app.lyrics_track_offset_ms(now);
    let reported = lyric_time(now.position_ms, offset_ms);
    let frame_s = ui.input(|i| i.time);

    let ctx = ui.ctx().clone();
    let shared: Arc<Mutex<Option<Stage>>> = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(egui::Id::unique(("lyrics-stage", id)), || {
            Arc::new(Mutex::new(None))
        })
        .clone()
    });
    let mut guard = shared.lock().expect("lyrics stage");
    // Hash every line only when the words, the track or the options changed;
    // the stage holds the lyrics it keyed, so a matching pointer means the
    // same words (a freed one's address could be reused, a held one cannot).
    let key_opts = options_key(&options, &config);
    let key = match guard.as_ref() {
        Some(stage)
            if stage.key_opts == key_opts
                && stage.key_uri == now.uri
                && stage
                    .key_src
                    .as_ref()
                    .is_some_and(|src| Arc::ptr_eq(src, lyrics)) =>
        {
            stage.key
        }
        _ => lyrics_key(lyrics, &now.uri, &options, &config),
    };
    if guard.as_ref().is_none_or(|s| s.key != key) {
        *guard = Some(Stage {
            key,
            key_src: Some(Arc::clone(lyrics)),
            key_uri: now.uri.clone(),
            key_opts,
            layout_key: 0,
            layout_scratch: String::new(),
            timeline: Timeline::build(lyrics, options),
            layouts: Vec::new(),
            sweeps: Vec::new(),
            animator: Animator::new(config),
            policy: Policy::default(),
            manager: Manager::default(),
            ripple: Ripple::default(),
            anims: Vec::new(),
            offsets: Vec::new(),
            settled: Vec::new(),
            tops: Vec::new(),
            heights: Vec::new(),
            footer: 0.0,
            center: 0.0,
            last_time: reported.max(0.0),
            still_since: 0.0,
            atlas_fill: 0.0,
            atlas_size: [0, 0],
            text_options: None,
            rippling: false,
            clock: Clock::default(),
            press_line: None,
            press: 0.0,
        });
    }
    let stage = guard.as_mut().expect("a stage");
    let credits_visible = credits_visible(app, lyrics);
    if !credits_visible {
        stage.footer = 0.0;
    }
    // A provider can return an equivalent answer in a new Arc. Remember
    // it too, or every frame after the refresh hashes the whole song.
    if !stage
        .key_src
        .as_ref()
        .is_some_and(|src| Arc::ptr_eq(src, lyrics))
    {
        stage.key_src = Some(Arc::clone(lyrics));
    }
    let time = stage.clock.frame(reported, frame_s, playing).max(0.0);
    let kind = stage.timeline.kind;
    let handover = handover && kind != Kind::Static;
    let width = rect.width();
    let height = rect.height();
    let ppp = ctx.pixels_per_point();
    let font = if kind == Kind::Static {
        layout::base_font(Kind::Static, width) * look.font
            / layout::base_font(Kind::Syllable, width)
    } else {
        look.font
    };
    let metrics = Metrics {
        font,
        spacing: settings.lyrics_line_spacing.clamp(50, 200) as f32 / 100.0,
        width,
        pad_left: look.pad_left,
        pad_right: look.pad_right,
        bloom: bloom_style,
        wide_duet,
    };
    // One fonts lock per frame: the atlas's fill and size, and the shape of
    // its definitions. A font reload rebuilds the atlas even when its options
    // did not change (the app installs system fallbacks as it meets new
    // scripts); hashing the definitions' shape catches that.
    let (fill, atlas_size, text_options, definitions_hash) = ctx.fonts(|fonts| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let definitions = fonts.definitions();
        for name in definitions.font_data.keys() {
            name.hash(&mut hasher);
        }
        for (family, names) in &definitions.families {
            family.hash(&mut hasher);
            names.hash(&mut hasher);
        }
        (
            fonts.font_atlas_fill_ratio(),
            fonts.font_image_resolution(),
            *fonts.options(),
            hasher.finish(),
        )
    });
    // A rebuild (new fonts, a zoom change, new text options, or passing 80%
    // full) starts a fresh atlas. Growth also changes the ratio, but
    // re-laying out on those rare frames is cheap and far safer than keeping
    // a galley whose atlas coordinates now point at different glyphs.
    let atlas_reset = atlas_rebuilt(
        (
            stage.atlas_size,
            stage.atlas_fill,
            stage.text_options.as_ref(),
        ),
        (atlas_size, fill, &text_options),
    );
    stage.atlas_fill = fill;
    stage.atlas_size = atlas_size;
    stage.text_options = Some(text_options);
    let layout_key = {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (
            font.to_bits(),
            width.to_bits(),
            look.pad_left.to_bits(),
            look.pad_right.to_bits(),
            ppp.to_bits(),
            metrics.spacing.to_bits(),
        )
            .hash(&mut hasher);
        (bloom_style, wide_duet, system_font).hash(&mut hasher);
        definitions_hash.hash(&mut hasher);
        hasher.finish()
    };
    // Laid out once per geometry, font or atlas change. egui rebuilds its
    // font atlas when it passes 80% full or when its fonts are reloaded, and
    // a galley kept from before that reset points at glyphs no longer there.
    let first_layout = stage.layout_key == 0;
    let relaid = needs_layout(stage.layout_key, layout_key, atlas_reset);
    if relaid {
        stage.layouts = layout::layout(
            ui.painter(),
            &stage.timeline.lines,
            kind,
            &metrics,
            &mut stage.layout_scratch,
        );
        stage.sweeps = if bloom_style {
            stage
                .layouts
                .iter()
                .zip(&stage.timeline.lines)
                .map(|(layout, line)| layout::sweep(layout, line))
                .collect()
        } else {
            Vec::new()
        };
        stage.layout_key = layout_key;
        if !first_layout {
            stage.manager.relayout();
        }
    }

    let now_s = ui.input(|i| i.time);
    let dt = ui
        .input(|i| i.unstable_dt)
        .clamp(0.0, super::frame::longest_step(fps_cap));
    let center = match look.anchor {
        Anchor::Center { lift, .. } => height * 0.5 - lift,
        Anchor::Top(top) => top,
    };
    stage.center = center;
    stage.manager.top = match look.anchor {
        Anchor::Center { rest_top, .. } => (height * rest_top - center).min(0.0),
        Anchor::Top(_) => 0.0,
    };
    stage.manager.smooth = smooth;
    // Bloom and Handover move each row on its own.
    let own_rows = bloom_style || handover;
    stage.manager.rows = own_rows;
    stage.manager.per_reference = metrics.font / 56.0;

    let lines = &stage.timeline.lines;
    let layouts = &stage.layouts;
    let gap = metrics.line_gap();
    let row_height = metrics.line_height(metrics.font);

    let handover = handover.then(|| scroll::handover(lines, time));
    let timed = if let Some(handover) = handover {
        Some(Timed::Handover(handover.ms))
    } else {
        (bloom_style && !minimal).then(|| Timed::Bloom(bloom::scroll_ms(lines, time)))
    };
    let lead = handover.map_or(early, |handover| early.max(handover.lead));
    let (target, motion) = stage.policy.decide(lines, time, lead);
    let sweeps = &stage.sweeps;
    let hide_blur = stage.manager.hide_blur;
    let mut anims_buf = std::mem::take(&mut stage.anims);
    stage.animator.animate_into(
        &mut anims_buf,
        lines,
        kind,
        time,
        dt,
        now_s,
        hide_blur,
        target,
        &|i| sweeps.get(i).and_then(Option::as_ref),
        reduced_motion,
    );
    stage.anims = anims_buf;
    // The view's own fade, as when full screen crossfades the words with Up
    // Next: the glyphs go through a paint callback that egui's opacity does
    // not reach, so it scales every line here instead.
    let fade = ui.opacity();
    if fade < 1.0 {
        for anim in &mut stage.anims {
            anim.opacity *= fade;
        }
    }
    let anims = &stage.anims;

    // Where each line is, interludes opening and background vocals folding.
    let n = layouts.len();
    let mut offsets = std::mem::take(&mut stage.offsets);
    offsets.clear();
    offsets.resize(n, 0.0);
    let mut settled = std::mem::take(&mut stage.settled);
    settled.clear();
    settled.resize(n, 0.0);
    let mut accumulated = 0.0;
    let mut settled_y = 0.0;
    let scroll_time = time + lead;
    let interlude_room = |l: &LineLayout| {
        if bloom_style {
            l.height + gap
        } else {
            row_height
        }
    };
    let interlude_centre = |l: &LineLayout| {
        if bloom_style {
            l.height / 2.0
        } else {
            (row_height - gap) / 2.0
        }
    };
    let slot = |i: usize| {
        let l = &layouts[i];
        let next = layouts.get(i + 1);
        let next_y = next.map_or(l.y + l.height + gap, |n| n.y);
        let above = if i > 0 {
            layouts[i - 1].y + layouts[i - 1].height
        } else {
            l.y
        };
        let g = if next.is_some_and(|n| n.background) {
            0.0
        } else {
            gap
        };
        (next_y - above - g).max(0.0)
    };
    for i in 0..n {
        let l = &layouts[i];
        let anim = anims.get(i);
        if l.interlude {
            let line = &lines[i];
            let open = scroll_time >= line.start
                && scroll_time <= line.end - timeline::PRE_HIDDEN_DOT_LINE_MS;
            let open = if open { 1.0 } else { 0.0 };
            settled[i] = l.y + settled_y + interlude_centre(l) * open;
            settled_y += interlude_room(l) * open;
            let scale = anim.map_or(0.0, |a| a.scale.clamp(0.0, 1.0));
            offsets[i] = l.y + accumulated + interlude_centre(l) * scale;
            accumulated += interlude_room(l) * scale;
        } else {
            settled[i] = l.y + settled_y;
            if l.background {
                settled_y -= slot(i) * (1.0 - anim.map_or(1.0, |a| a.presence_goal));
            }
            let fold = if l.background {
                1.0 - anim.map_or(1.0, |a| a.presence)
            } else {
                0.0
            };
            offsets[i] = l.y + accumulated - slot(i) * fold * animator::BACKGROUND_FOLDED_SHIFT;
            accumulated -= slot(i) * fold;
        }
    }
    let footer_start = layouts.last().map_or(0.0, |last| {
        if last.background {
            last.y + last.height + accumulated
        } else {
            offsets[n - 1] + last.height
        }
    });

    // The line to hold: a lead with no words of its own lends it to its
    // background vocals.
    let target = target.map(|i| {
        let next = layouts.get(i + 1);
        if lines[i].words.is_empty()
            && next.is_some_and(|n| n.background)
            && lines.get(i + 1).is_some_and(|n| n.group == lines[i].group)
        {
            i + 1
        } else {
            i
        }
    });
    let align_top = matches!(look.anchor, Anchor::Top(_));
    let mut target_y = target.map(|i| {
        let half = if align_top {
            if layouts[i].interlude {
                -interlude_centre(&layouts[i])
            } else {
                0.0
            }
        } else if layouts[i].interlude {
            0.0
        } else {
            (layouts[i].height / 2.0).min((center - gap).max(0.0))
        };
        -(settled[i] + half)
    });
    let content = layouts.last().map_or(0.0, |l| l.y + l.height) + accumulated + stage.footer;
    let last_end = stage.timeline.last_end;
    if kind != Kind::Static
        && let Some(aimed) = target_y
        && stage.footer > 0.0
        && time >= last_end
    {
        let reachable = height - look.foot - look.mask.1 - center - content;
        if aimed > reachable {
            target_y = Some(reachable.max(aimed - height * 0.4));
        }
    }
    let mut scroll_index = target;
    // How much of the line to hold is in view, scrolled to `scroll`.
    let in_view = |scroll: f32, offsets: &[f32]| {
        target.map_or(f32::INFINITY, |i| {
            let top = center + scroll + offsets[i];
            let bottom = top + layouts[i].height;
            (bottom.min(height) - top.max(0.0)).max(0.0)
        })
    };
    let mut visible = in_view(stage.manager.scroll, &offsets);
    // Untimed words that scroll through with the song.
    let scrolls_along = kind == Kind::Static && static_scroll && now.duration_ms > 0 && n > 0;
    if kind == Kind::Static {
        target_y = None;
        if scrolls_along {
            let through = (time / f64::from(now.duration_ms)).clamp(0.0, 1.0) as f32;
            let reached = through * (content - stage.footer);
            target_y = Some(-reached);
            scroll_index = Some(settled.iter().rposition(|y| *y <= reached).unwrap_or(0));
            visible = f32::INFINITY;
        }
    }

    // The hand on the lyrics.
    let response = ui.interact(
        rect,
        ui.scope_id().with(("lyrics-stage", id)),
        // Pointer only: nothing here answers a key, so Tab passes it by.
        Sense::CLICK | Sense::DRAG,
    );
    let now_ms = now_s * 1000.0;
    // Only the primary button (or a touch) drags the lyrics: a held middle
    // button belongs to autoscroll below.
    let primary = egui::PointerButton::Primary;
    if response.drag_started_by(primary) {
        stage.manager.drag_start(now_ms);
    }
    if response.dragged_by(primary) {
        stage.manager.drag(now_ms, response.drag_delta().y, content);
    }
    if response.drag_stopped_by(primary) {
        stage.manager.drag_end(now_ms);
    }
    if look.wheel && ui.rect_contains_pointer(rect) {
        let wheel = ui.input(|i| i.smooth_scroll_delta.y);
        if wheel != 0.0 {
            stage.manager.wheel(now_ms, wheel, content);
            ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
        }
    }
    if look.wheel {
        // Middle-click autoscroll (Windows, and Linux by choice) moves the
        // stage as the wheel does. The stage scrolls down from `top` to
        // `top - range`; autoscroll counts from 0 to `range`.
        let top = stage.manager.top;
        let range = (top + content.max(0.0)).max(0.0);
        if let Some(offset) =
            crate::autoscroll::stage(ui, &response, top - stage.manager.scroll, range)
        {
            let dy = (top - offset) - stage.manager.scroll;
            stage.manager.wheel(now_ms, dy, content);
        }
    }
    // Shortcuts belong to the main lyrics surface, never the sidebar card.
    let shortcuts = look.wheel
        && ui.is_enabled()
        && app.dialog.is_none()
        && !ctx.text_edit_focused()
        && !egui::Popup::is_any_open(&ctx);
    let peek =
        shortcuts && ui.input(|input| input.modifiers.is_none() && input.key_down(egui::Key::C));
    let before = stage.manager.scroll;
    let snapped = stage.manager.update(
        now_ms,
        dt,
        content,
        scroll_index.filter(|_| target_y.is_some()),
        target_y,
        motion == Motion::Snap || reduced_motion,
        visible,
    );
    if peek {
        // Keep playback and auto-scroll running underneath the preview.
        ctx.request_repaint();
    }
    let rippling = if own_rows {
        let mut tops = std::mem::take(&mut stage.tops);
        tops.clear();
        tops.extend_from_slice(&offsets);
        let mut heights = std::mem::take(&mut stage.heights);
        heights.clear();
        heights.extend(layouts.iter().map(|l| l.height));
        let rippling = stage.ripple.update(
            before,
            stage.manager.scroll,
            scroll_index,
            &tops,
            &heights,
            center,
            height,
            dt,
            snapped || motion == Motion::Snap || reduced_motion,
            stage.manager.hide_blur,
            timed,
        );
        stage.tops = tops;
        stage.heights = heights;
        rippling
    } else {
        stage.ripple = Ripple::default();
        false
    };
    stage.rippling = rippling;
    let scroll = if peek {
        (height * 0.30 - center - footer_start).min(stage.manager.top)
    } else {
        stage.manager.scroll
    };
    let row_offset = |i: usize| {
        if own_rows && !peek {
            stage.ripple.offset(i)
        } else {
            0.0
        }
    };
    let line_top = |i: usize| rect.top() + center + scroll + offsets[i] + row_offset(i);

    // Taps and keyboard seeks share the same offset and immediate feedback.
    let mut seek = None;
    if shortcuts && kind != Kind::Static {
        let direction = ui.input_mut(|input| {
            if !input.modifiers.is_none() {
                None
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::OpenBracket) {
                Some(false)
            } else if input.consume_key(egui::Modifiers::NONE, egui::Key::CloseBracket) {
                Some(true)
            } else {
                None
            }
        });
        if let Some(forward) = direction {
            seek = adjacent_line(lines, now.position_ms, offset_ms, seek_early, forward);
        }
    }
    // How far the hover box reaches past a line's words, up and down.
    let reach = 0.85 * rect.width() / 100.0;
    if response.clicked()
        && kind != Kind::Static
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let rows = (0..n)
            .filter(|&i| !layouts[i].interlude && anims.get(i).is_none_or(|a| a.presence >= 0.5))
            .map(|i| (i, line_top(i), layouts[i].height));
        if let Some(first) = row_at(pointer.y, reach, rows).and_then(|i| lines[i].words.first()) {
            seek = Some(seek_target(first.start, offset_ms, seek_early));
        }
    }
    if let Some(at) = seek {
        app.actions.push(Action::Seek(at));
        stage.clock.hold(lyric_time(at, offset_ms), now_s);
        stage.policy.tapped();
        stage.manager.return_to_active();
    }
    if response.hovered() && kind != Kind::Static {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let held =
        (kind != Kind::Static && response.is_pointer_button_down_on() && !response.dragged())
            .then(|| response.interact_pointer_pos())
            .flatten()
            .and_then(|pointer| {
                (0..n).find(|&i| {
                    let l = &layouts[i];
                    let top = line_top(i);
                    !l.interlude && pointer.y >= top && pointer.y <= top + l.height
                })
            });
    // Kept in locals while the layout closures borrow the stage; stored
    // back once the frame is painted.
    let mut press_line = stage.press_line;
    if held.is_some() {
        press_line = held;
    }
    let pressed = if held.is_some() { 1.0 } else { 0.0 };
    let mut press = if reduced_motion {
        pressed
    } else {
        stage.press + (pressed - stage.press) * (1.0 - (-dt / PRESS_EASE_S).exp())
    };
    if held.is_none() && press < 0.002 {
        press = 0.0;
        press_line = None;
    }
    let press_scale = |i: usize| {
        if press_line == Some(i) {
            1.0 - (1.0 - PRESSED_SCALE) * press
        } else {
            1.0
        }
    };
    // Spicy's hover (`Mixed.css`, `.line::before`): each line owns a soft box
    // behind its row that fades and grows in while the pointer is over it and
    // out once it leaves; nothing glides from line to line. Highlight on hover
    // off leaves the lines plain (no box, no unblur); a click still plays from one.
    let hovered_line =
        (hover_highlight && response.hovered() && !response.dragged() && kind != Kind::Static)
            .then(|| response.hover_pos())
            .flatten()
            .and_then(|pointer| {
                let rows = (0..n)
                    .filter(|&i| {
                        !layouts[i].interlude && anims.get(i).is_some_and(|a| a.presence >= 0.5)
                    })
                    .map(|i| (i, line_top(i), layouts[i].height));
                row_at(pointer.y, reach, rows)
            });
    // The line under the pointer, and every line it left whose box is still
    // fading out: how far each one's box and unblur have faded in, and how far
    // its box has grown. A pointer sweeping across several lines leaves each
    // of them to finish its own fade.
    let hover_lines = {
        // Keyed by the lyrics too: a line index kept from the last song would
        // fade a box onto the wrong line, or past the end of these lines.
        let lines_id = ui.scope_id().with(("lyrics-hover-lines", id, stage.key));
        let (mut now, mut fading) = ctx
            .data(|d| d.get_temp::<(Option<usize>, Vec<usize>)>(lines_id))
            .unwrap_or_default();
        now = now.filter(|&i| i < n);
        fading.retain(|&i| i < n);
        if hovered_line != now {
            if let Some(left) = now
                && !fading.contains(&left)
            {
                fading.push(left);
            }
            now = hovered_line;
        }
        fading.retain(|&i| Some(i) != now);
        let fade_ms = if reduced_motion { 0 } else { HOVER_FADE_MS };
        let grow_ms = if reduced_motion { 0 } else { HOVER_GROW_MS };
        let lit = |i: usize| {
            let on = hovered_line == Some(i);
            let v = hover_tween(
                &ctx,
                lines_id.with(i),
                on,
                fade_ms,
                Ease::Bezier(CSS_EASE),
                fps_cap,
            );
            let grow = hover_tween(
                &ctx,
                lines_id.with((i, "grow")),
                on,
                grow_ms,
                Ease::Stops(HOVER_GROW_STOPS),
                fps_cap,
            );
            (i, v, grow)
        };
        let lines: Vec<(usize, f32, f32)> = now
            .into_iter()
            .chain(fading.iter().copied())
            .map(lit)
            .collect();
        fading.retain(|&i| lines.iter().any(|&(line, v, _)| line == i && v > 0.0));
        ctx.data_mut(|d| d.insert_temp(lines_id, (now, fading)));
        lines
    };
    let hover_of = |i: usize| {
        hover_lines
            .iter()
            .filter(|(line, _, _)| *line == i)
            .map(|(_, v, _)| *v)
            .fold(0.0_f32, f32::max)
    };
    {
        let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
        for &(i, lit, grow) in &hover_lines {
            if lit <= 0.01 {
                continue;
            }
            let mut row = hover_row_full(rect, &look, &layouts[i], line_top(i));
            if let Some(anim) = anims.get(i) {
                let scale = anim.scale * press_scale(i);
                if (scale - 1.0).abs() > 1e-4 {
                    let l = &layouts[i];
                    let x = rect.left() + l.start_x();
                    let top = line_top(i);
                    let line_mode = kind == Kind::Line;
                    let pivot_y = if line_mode {
                        top + if config.bloom && !config.minimal {
                            l.lyric_height
                        } else {
                            l.height / 2.0
                        }
                    } else if config.bloom && !config.minimal {
                        top + l.lyric_height
                    } else {
                        top + l.height / 2.0
                    };
                    let pivot = pos2(
                        if l.right_aligned {
                            x + l.total_width
                        } else {
                            x
                        },
                        pivot_y,
                    );
                    let centre = row.center();
                    row = Rect::from_center_size(
                        pivot + (centre - pivot) * scale,
                        row.size() * scale,
                    );
                }
            }
            let (shown, radius, alpha) = hover_box(row, lit, grow);
            painter.rect_filled(shown, radius, egui::Color32::from_white_alpha(alpha));
        }
    }

    // Paint.
    let mut batch = Batch::new(&ctx);
    batch.mask(
        rect.with_max_y(rect.bottom() - look.foot),
        look.mask.0,
        look.mask.1,
    );
    batch.split(rect.top() + center);
    for i in 0..n {
        let (Some(anim), l) = (anims.get(i), &layouts[i]) else {
            continue;
        };
        if anim.opacity <= 0.01 {
            continue;
        }
        let top = line_top(i);
        // The mask is fully transparent within `look.mask` points of the
        // edge, and a shadow reaches at most about three sigmas (well under
        // 64 points) past its line. Anything beyond that cannot show.
        if top + l.height < rect.top() - 64.0 || top > rect.bottom() + 64.0 {
            continue;
        }
        let x = rect.left() + l.start_x();
        let line = &lines[i];
        let lyric = l.font / if l.background { 0.75 } else { 1.0 };
        let css = lyric / 56.0;
        if l.interlude {
            paint_dots(
                &mut batch,
                l,
                anim,
                x,
                top,
                config.bloom,
                config.glow,
                metrics.font,
            );
            continue;
        }
        if kind == Kind::Static {
            for piece in &l.words {
                batch.glyphs(
                    &piece.galley,
                    pos2(x, top) + piece.offset,
                    TSTransform::IDENTITY,
                    Fill::Solid(anim.opacity),
                    None,
                );
            }
            paint_notes(
                &mut batch,
                l,
                x,
                top,
                TSTransform::IDENTITY,
                anim.opacity * 0.65,
                0.0,
            );
            continue;
        }
        let line_mode = kind == Kind::Line || line.line_timed;
        let pivot_y = if line_mode {
            top + if config.bloom && !config.minimal {
                l.lyric_height
            } else {
                l.height / 2.0
            }
        } else if l.background && config.background_pop {
            top
        } else if config.bloom && !config.minimal {
            top + l.lyric_height
        } else {
            top + l.height / 2.0
        };
        let pivot = pos2(
            if l.right_aligned {
                x + l.total_width
            } else {
                x
            },
            pivot_y,
        );
        let scale = anim.scale * press_scale(i);
        let line_transform = if (scale - 1.0).abs() > 1e-4 {
            scale_about(pivot, scale)
        } else {
            TSTransform::IDENTITY
        };
        let hover = hover_of(i);
        let blur = anim.blur * css * (1.0 - hover);
        if line_mode {
            let bright = config.bright() * anim.opacity;
            let dim = config.line_dim() * anim.opacity;
            let active = anim.state == State::Active && !config.bloom;
            let glow_alpha = (anim.line_glow * 0.5).clamp(0.0, 1.0);
            let glow = (config.glow && glow_alpha > 0.02).then_some((
                glow_alpha * anim.opacity,
                (4.0 + 8.0 * anim.line_glow) * css,
            ));
            let full_h = l.lyric_height.max(1.0);
            for piece in &l.words {
                let origin = pos2(x, top) + piece.offset;
                if active {
                    let fill = if l.rtl {
                        wipe(
                            anim.line_gradient,
                            l.max_row_width,
                            piece.offset.x,
                            bright,
                            dim,
                            true,
                            0.0,
                        )
                    } else {
                        let pos = anim.line_gradient;
                        Fill::Wipe {
                            along: piece.offset.y,
                            lo: pos / 100.0 * full_h,
                            hi: (pos + 20.0) / 100.0 * full_h,
                            left: bright,
                            right: dim,
                            vertical: true,
                        }
                    };
                    batch.glyphs(&piece.galley, origin, line_transform, fill, glow);
                } else {
                    let alpha = hovered_alpha(
                        inactive_alpha(&config, anim, l.background, config.line_dim()),
                        bright,
                        hover,
                    );
                    let blur = if anim.active { 0.0 } else { blur };
                    let (fill, shadow) = shadow_only(alpha, blur);
                    batch.glyphs(&piece.galley, origin, line_transform, fill, shadow);
                }
            }
            let alpha = if active {
                bright
            } else {
                hovered_alpha(
                    inactive_alpha(&config, anim, l.background, config.line_dim()),
                    bright,
                    hover,
                )
            };
            paint_notes(
                &mut batch,
                l,
                x,
                top,
                line_transform,
                alpha * 0.65,
                if active { 0.0 } else { blur },
            );
            continue;
        }
        let active = anim.state == State::Active;
        let (dim_alpha, lit_alpha) = if l.background {
            (config.background_dim(), config.background_bright())
        } else {
            (config.dim(), config.bright())
        };
        let inactive = hovered_alpha(
            inactive_alpha(&config, anim, l.background, config.dim()),
            lit_alpha * anim.opacity,
            hover,
        );
        let em = l.font;
        let fade = if config.bloom {
            bloom::FADE_EM * em
        } else {
            0.0
        };
        for piece in &l.words {
            let Some(word) = anim.words.get(piece.word) else {
                continue;
            };
            let glued = |w: usize| l.glued.get(w).copied().unwrap_or(false);
            let a = anchor(
                piece.word > 0 && glued(piece.word),
                glued(piece.word + 1),
                l.rtl,
            );
            let origin = pos2(x, top) + piece.offset;
            let (w, h) = (piece.width(), piece.height());
            if let Some(k) = piece.letter {
                let Some(letter) = word.letters.get(k) else {
                    continue;
                };
                let word_pivot = pos2(
                    origin.x - piece.start_x + piece.full_width * a,
                    origin.y + h / 2.0,
                );
                let letter_pivot = pos2(origin.x + w / 2.0, origin.y + h / 2.0);
                let ly = if config.bloom {
                    boosted_lift(letter.y, boost) * em
                } else {
                    boosted_lift(letter.y, boost) * lyric * 2.0
                };
                let lx = if config.bloom {
                    letter.x * boost * em
                } else {
                    0.0
                };
                let transform = line_transform
                    * scale_about(word_pivot, boosted_scale(word.scale, boost))
                    * shift(0.0, boosted_lift(word.y, boost) * lyric)
                    * scale_about(letter_pivot, boosted_scale(letter.scale, boost))
                    * shift(lx, ly);
                let glow_blur = if config.bloom {
                    letter.glow_radius * em
                } else {
                    (4.0 + 12.0 * letter.glow) * css
                };
                let glow_alpha =
                    (letter.glow * if config.bloom { 1.0 } else { 1.85 }).clamp(0.0, 1.0);
                let glow = (config.glow && glow_alpha > 0.02)
                    .then_some((glow_alpha * anim.opacity, glow_blur));
                let settling =
                    config.bloom && !active && anim.state == State::Sung && letter.gradient < 99.5;
                if !active && !settling {
                    let (fill, shadow) = shadow_only(inactive, blur);
                    if config.bloom
                        && let Some(glow) = glow
                    {
                        batch.glyphs(&piece.galley, origin, transform, Fill::None, Some(glow));
                    }
                    batch.glyphs(&piece.galley, origin, transform, fill, shadow);
                } else {
                    let bright = if settling {
                        dim_alpha + (lit_alpha - dim_alpha) * anim.lit
                    } else {
                        lit_alpha
                    } * anim.opacity;
                    let (full, start) = if config.bloom {
                        (w, 0.0)
                    } else {
                        (piece.full_width, piece.start_x)
                    };
                    let fill = wipe(
                        letter.gradient,
                        full,
                        start,
                        bright,
                        dim_alpha * anim.opacity,
                        l.rtl,
                        fade,
                    );
                    batch.glyphs(&piece.galley, origin, transform, fill, glow);
                }
                continue;
            }
            let pivot = pos2(origin.x + w * a, origin.y + h / 2.0);
            let transform = line_transform
                * scale_about(pivot, boosted_scale(word.scale, boost))
                * shift(0.0, boosted_lift(word.y, boost) * lyric);
            if !active {
                let (fill, shadow) = shadow_only(inactive, blur);
                batch.glyphs(&piece.galley, origin, transform, fill, shadow);
                continue;
            }
            let glow_alpha = (word.glow * 0.35).clamp(0.0, 1.0);
            let glow = (config.glow && glow_alpha > 0.02)
                .then_some((glow_alpha * anim.opacity, (4.0 + 2.0 * word.glow) * css));
            let fill = wipe(
                word.gradient,
                piece.full_width,
                piece.start_x,
                lit_alpha * anim.opacity,
                dim_alpha * anim.opacity,
                l.rtl,
                fade,
            );
            batch.glyphs(&piece.galley, origin, transform, fill, glow);
        }
        let notes_alpha = if active {
            lit_alpha * anim.opacity
        } else {
            inactive
        };
        paint_notes(
            &mut batch,
            l,
            x,
            top,
            line_transform,
            notes_alpha * 0.65,
            if active { 0.0 } else { blur },
        );
    }
    #[cfg(test)]
    {
        let drawn: Vec<(String, Rect)> = (0..n)
            .filter(|&i| !layouts[i].interlude && anims.get(i).is_some_and(|a| a.opacity > 0.01))
            .filter_map(|i| {
                let top = line_top(i);
                let x = rect.left() + layouts[i].start_x();
                let line = Rect::from_min_size(
                    pos2(x, top),
                    vec2(layouts[i].total_width, layouts[i].height),
                );
                let words: Vec<&str> = lines[i].words.iter().map(|w| w.text.as_str()).collect();
                let mut text = String::new();
                for (w, word) in words.iter().enumerate() {
                    if w > 0 && !lines[i].words[w].glued {
                        text.push(' ');
                    }
                    text.push_str(word);
                }
                (line.intersects(rect)).then_some((text, line.intersect(rect)))
            })
            .collect();
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("lyrics-drawn"), drawn));
        let dots: Vec<(Rect, Rect)> = (0..n)
            .filter(|&i| {
                layouts[i].interlude
                    && anims.get(i).is_some_and(|a| {
                        let scale = if config.bloom { 1.0 } else { a.scale };
                        a.opacity > 0.01 && scale * a.group_scale > 0.01
                    })
            })
            .filter(|&i| {
                let top = line_top(i);
                let height = layouts[i].height;
                top + height >= rect.top() - 64.0 && top <= rect.bottom() + 64.0
            })
            .map(|i| {
                let l = &layouts[i];
                // The dots are painted centred on `line_top`, not hung from it.
                let centre = pos2(rect.left() + l.start_x() + l.total_width / 2.0, line_top(i));
                (
                    Rect::from_center_size(centre, vec2(l.total_width, l.height)),
                    rect,
                )
            })
            .collect();
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("lyrics-dots"), dots));
    }
    batch.paint(ui.painter(), rect);

    // Back to the song, when the hand has left it out of sight, unless the
    // listener turned the button off.
    if scroll_to_active
        && stage.manager.hide_blur
        && kind != Kind::Static
        && let Some(i) = target
    {
        let top = line_top(i);
        let above = top + layouts[i].height <= rect.top();
        let below = top >= rect.bottom();
        if above || below {
            let size = 38.0;
            // At the edge the line lies on, as Spicy's scroll-to-active does:
            // the top when it is above, the foot when it is below. On the
            // left side, which the view-switch pill and the controls leave
            // free in every lyrics view.
            let edge = if above {
                rect.top() + size / 2.0 + 16.0
            } else {
                rect.bottom() - look.foot - size / 2.0 - 16.0
            };
            let at = Rect::from_center_size(
                pos2(rect.left() + size / 2.0 + 16.0, edge),
                vec2(size, size),
            );
            let button = ui.interact(
                at,
                ui.scope_id().with(("lyrics-return", id)),
                Sense::click(),
            );
            let painter = ui.painter();
            painter.circle_filled(
                at.center(),
                size / 2.0,
                egui::Color32::from_white_alpha(if button.hovered() { 46 } else { 30 }),
            );
            painter.circle_stroke(
                at.center(),
                size / 2.0 - 0.5,
                egui::Stroke::new(1.0, egui::Color32::from_white_alpha(40)),
            );
            theme::paint_icon(
                ui,
                if above {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                },
                Rect::from_center_size(at.center(), vec2(18.0, 18.0)),
                18.0,
                egui::Color32::WHITE,
            );
            let name = crate::i18n::gettext(app.locale, "Back to the current line");
            button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &*name));
            theme::focus_ring(ui, &button);
            if button
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(name)
                .clicked()
            {
                stage.manager.return_to_active();
            }
        }
    }

    // Keep the frames coming while anything moves.
    let moving =
        stage.animator.tweening(now_s) || stage.manager.moving() || stage.rippling || press > 0.0;
    stage.press = press;
    stage.press_line = press_line;
    if (time - stage.last_time).abs() > 0.5 {
        stage.still_since = now_s;
    }
    stage.last_time = time;
    // The words were posed before the scroll moved on, so a blur it hid or
    // gave back shows from the next frame.
    let blur_changed = stage.manager.hide_blur != hide_blur;
    let song_moves = if playing {
        !song_done(kind, scrolls_along, time, last_end)
    } else {
        now_s - stage.still_since < SETTLE_S
    };
    if moving || blur_changed || song_moves {
        let wait = if playing && low {
            // Low-performance mode has no blur or glow to carry, so about 30
            // frames a second are enough.
            std::time::Duration::from_millis(33)
        } else {
            super::frame::full_rate(app.screen_hz)
        };
        super::frame::request(&ctx, fps_cap, wait);
    } else {
        // As `visible` was, from where the scroll is now.
        let visible = if scrolls_along {
            f32::INFINITY
        } else {
            in_view(stage.manager.scroll, &offsets)
        };
        if let Some(wait) = stage.manager.takes_over_in(now_ms, visible) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait / 1000.0));
        }
    }
    stage.offsets = offsets;
    stage.settled = settled;

    // A preview can reveal a hidden footer without reserving scroll space for it.
    let footer = (n > 0 && (credits_visible || peek)).then(|| {
        let top = rect.top() + center + scroll + footer_start + row_offset(n);
        Rect::from_min_size(
            pos2(rect.left() + look.pad_left, top),
            vec2(
                (width - look.pad_left - look.pad_right).max(1.0),
                stage.footer.max(1.0),
            ),
        )
    });
    Shown {
        footer,
        finished: time >= last_end,
    }
}

/// The stage by itself in the whole of `ui`, for tests of what it asks for.
#[cfg(test)]
pub fn show_alone(app: &mut App, ui: &mut egui::Ui, lyrics: &Arc<Lyrics>) {
    let look = Look {
        font: 40.0,
        pad_left: 20.0,
        pad_right: 20.0,
        line_end_pad: 0.0,
        anchor: Anchor::Center {
            lift: 0.0,
            rest_top: 0.3,
        },
        mask: (8.0, 28.0),
        foot: 0.0,
        minimal: false,
        wheel: true,
    };
    let rect = ui.max_rect();
    show(app, ui, rect, "alone", lyrics, look);
}

/// The lines the last frame drew, their text and where, for tests.
#[cfg(test)]
pub fn drawn(ctx: &egui::Context) -> Vec<(String, Rect)> {
    ctx.data(|d| d.get_temp(egui::Id::unique("lyrics-drawn")))
        .unwrap_or_default()
}

/// The interlude dots the last frame drew, each row's box with the view it
/// was drawn in, for tests.
#[cfg(all(test, feature = "demo"))]
pub fn drawn_dots(ctx: &egui::Context) -> Vec<(Rect, Rect)> {
    ctx.data(|d| d.get_temp(egui::Id::unique("lyrics-dots")))
        .unwrap_or_default()
}

/// Records how tall the credits under the lyrics are, for the scroll.
pub fn set_footer_height(ctx: &egui::Context, id: &str, height: f32) {
    let shared: Option<Arc<Mutex<Option<Stage>>>> =
        ctx.data(|d| d.get_temp(egui::Id::unique(("lyrics-stage", id))));
    if let Some(shared) = shared
        && let Ok(mut guard) = shared.lock()
        && let Some(stage) = guard.as_mut()
    {
        stage.footer = height;
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_dots(
    batch: &mut Batch,
    l: &LineLayout,
    anim: &LineAnim,
    x: f32,
    centre_y: f32,
    bloom: bool,
    glow: bool,
    font: f32,
) {
    let group_scale = (if bloom { 1.0 } else { anim.scale } * anim.group_scale).clamp(0.0, 1.3);
    if group_scale < 0.01 {
        return;
    }
    let (Some(first), Some(last)) = (l.words.first(), l.words.last()) else {
        return;
    };
    let centre_x =
        x + (first.offset.x + first.width() / 2.0 + last.offset.x + last.width() / 2.0) / 2.0;
    let group = scale_about(pos2(centre_x, centre_y), group_scale);
    for (d, piece) in l.words.iter().enumerate() {
        let Some(dot) = anim.words.get(d) else {
            continue;
        };
        let opacity = dot.glow.clamp(0.0, 1.0) * anim.opacity;
        let (w, h) = (piece.width(), piece.height());
        let origin = pos2(x + piece.offset.x, centre_y - h / 2.0);
        let pivot = pos2(origin.x + w / 2.0, centre_y);
        let scale = dot.scale.clamp(0.0, 1.5);
        let transform = group * scale_about(pivot, scale) * shift(0.0, dot.y * font);
        let halo = dot.dot_glow.clamp(0.0, 1.0);
        let shadow = (glow && !bloom && halo * 0.9 > 0.02)
            .then_some((halo * 0.9 * anim.opacity, (4.0 + 6.0 * halo) * font / 56.0));
        batch.glyphs(
            &piece.galley,
            origin,
            transform,
            Fill::Solid(opacity),
            shadow,
        );
    }
}

fn paint_notes(
    batch: &mut Batch,
    l: &LineLayout,
    x: f32,
    top: f32,
    transform: TSTransform,
    alpha: f32,
    blur: f32,
) {
    for note in &l.notes {
        let origin = pos2(x, top) + note.offset;
        let (fill, shadow) = shadow_only(alpha.clamp(0.0, 1.0), blur);
        batch.glyphs(&note.galley, origin, transform, fill, shadow);
    }
}

#[cfg(test)]
mod tests {
    /// The painted box reaches into the gap between lines, so the pointer
    /// there belongs to the nearer line rather than to none.
    #[test]
    fn the_gap_between_lines_hovers_the_nearer_one() {
        let rows = || [(0, 0.0, 50.0), (1, 60.0, 50.0)].into_iter();
        assert_eq!(super::row_at(54.0, 8.0, rows()), Some(0));
        assert_eq!(super::row_at(56.0, 8.0, rows()), Some(1));
        assert_eq!(super::row_at(130.0, 8.0, rows()), None);
    }

    use super::*;

    #[test]
    fn the_song_is_done_with_untimed_words_and_after_the_last_line() {
        assert!(song_done(Kind::Static, false, 5_000.0, 90_000.0));
        assert!(!song_done(Kind::Static, true, 5_000.0, 90_000.0));
        for kind in [Kind::Line, Kind::Syllable] {
            assert!(!song_done(kind, false, 5_000.0, 90_000.0));
            assert!(!song_done(kind, false, 91_000.0, 90_000.0), "settling");
            assert!(song_done(kind, false, 93_000.0, 90_000.0));
        }
    }

    /// Spicy's hover: a tenth of white, 16 px corners,
    /// 90% at rest and 105% once in; a hovered line comes up to the lit
    /// alpha and never goes below where it was.
    #[test]
    fn the_hover_box_and_line_follow_spicy() {
        let rest = Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 60.0));
        let (shown, radius, alpha) = hover_box(rest, 1.0, 1.0);
        assert!((shown.width() - 210.0).abs() < 0.01);
        assert_eq!(shown.center(), rest.center());
        assert_eq!((radius, alpha), (16, 26));
        let (shown, _, alpha) = hover_box(rest, 0.0, 0.0);
        assert!((shown.height() - 54.0).abs() < 0.01);
        assert_eq!(alpha, 0);
        // A short box keeps its corners within half its height.
        let thin = Rect::from_min_size(pos2(0.0, 0.0), vec2(80.0, 8.0));
        assert!(hover_box(thin, 1.0, 1.0).1 <= 4);

        assert_eq!(hovered_alpha(0.3, 0.9, 0.0), 0.3);
        assert!((hovered_alpha(0.3, 0.9, 1.0) - 0.9).abs() < 1e-6);
        assert!((hovered_alpha(0.3, 0.9, 0.5) - 0.6).abs() < 1e-6);
        assert_eq!(hovered_alpha(0.95, 0.9, 1.0), 0.95);
    }

    /// The hover box covers its line's whole row plus Spicy's container
    /// units, and grows on Spicy's curve: fast at first, settled at the end.
    #[test]
    fn the_hover_box_covers_the_row_on_spicys_curve() {
        let rect = Rect::from_min_size(pos2(100.0, 0.0), vec2(800.0, 600.0));
        let row = hover_row_in(rect, 40.0, 700.0, 60.0, 200.0);
        assert_eq!(row.left(), 100.0 + 40.0 - 4.0);
        assert_eq!(row.width(), 704.0);
        assert!((row.top() - 193.2).abs() < 1e-3);
        assert!((row.height() - 73.6).abs() < 1e-3);

        assert_eq!(Ease::Stops(HOVER_GROW_STOPS).at(0.0), 0.0);
        assert_eq!(Ease::Stops(HOVER_GROW_STOPS).at(1.0), 1.0);
        assert!((Ease::Stops(HOVER_GROW_STOPS).at(0.098) - 0.404).abs() < 1e-6);
        assert!((Ease::Stops(HOVER_GROW_STOPS).at(0.5) - 0.963).abs() < 0.01);
        let samples: Vec<f32> = (0..=20)
            .map(|i| Ease::Stops(HOVER_GROW_STOPS).at(i as f32 / 20.0))
            .collect();
        assert!(
            samples.windows(2).all(|pair| pair[1] >= pair[0]),
            "{samples:?}"
        );

        assert!(Ease::Bezier(CSS_EASE).at(0.0).abs() < 1e-4);
        assert!((Ease::Bezier(CSS_EASE).at(1.0) - 1.0).abs() < 1e-4);
        // `ease` is most of the way there by half time.
        assert!(
            (Ease::Bezier(CSS_EASE).at(0.5) - 0.8024).abs() < 0.002,
            "{}",
            Ease::Bezier(CSS_EASE).at(0.5)
        );
    }

    /// The grow runs as a CSS transition: leaving halfway turns it back from
    /// where it got to, and with no time it lands at once.
    #[test]
    fn a_hover_tween_turns_back_from_where_it_is() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("transition");
        let grow = Ease::Stops(HOVER_GROW_STOPS);
        let at = |time: f64, on: bool| {
            let mut value = 0.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |_| value = hover_tween(&ctx, id, on, 400, grow, None),
            );
            // No renderer applies the frame's texture changes here.
            output.textures_delta.clear();
            value
        };
        assert_eq!(at(0.0, true), 0.0);
        let half = at(0.2, true);
        assert!((half - grow.at(0.5)).abs() < 1e-4, "{half}");
        assert!((at(0.2, false) - half).abs() < 1e-4);
        assert!(at(0.3, false) < half);
        assert_eq!(at(1.0, false), 0.0);
        assert_eq!(hover_tween(&ctx, id.with(2), true, 0, grow, None), 1.0);
    }

    #[test]
    fn an_offset_moves_the_words_and_keeps_its_sign_before_the_start() {
        assert_eq!(lyric_time(10_000, 1_500), 11_500.0, "positive is earlier");
        assert_eq!(lyric_time(10_000, -1_500), 8_500.0);
        assert_eq!(lyric_time(500, -1_500), -1_000.0, "clamped after the clock");
    }

    #[test]
    fn a_tapped_line_lands_on_itself_whatever_the_offset() {
        assert_eq!(seek_target(10_000.0, 0, false), 10_000);
        assert_eq!(seek_target(10_000.0, 1_500, false), 8_500);
        assert_eq!(seek_target(10_000.0, -1_500, false), 11_500);
        assert_eq!(seek_target(10_000.0, -1_500, true), 11_200);
        assert_eq!(seek_target(200.0, 1_500, true), 0);
        for offset in [-1_500, 0, 900] {
            let at = seek_target(42_000.0, offset, false);
            assert_eq!(lyric_time(at, offset), 42_000.0);
        }
    }

    #[test]
    fn a_cached_layout_survives_until_the_type_or_atlas_changes() {
        assert!(needs_layout(0, 42, false), "the first frame lays out");
        assert!(
            !needs_layout(42, 42, false),
            "an unchanged frame keeps its layout"
        );
        assert!(
            needs_layout(42, 43, false),
            "a new column or size measures again"
        );
        assert!(
            needs_layout(42, 42, true),
            "an atlas rebuild invalidates its galleys"
        );
    }

    #[test]
    fn a_theme_switch_counts_as_an_atlas_rebuild() {
        use egui::epaint::{FontColorTransferFunction, text::TextOptions};
        let light = TextOptions {
            color_transfer_function: FontColorTransferFunction::LIGHT_MODE_DEFAULT,
            ..TextOptions::default()
        };
        let dark = TextOptions {
            color_transfer_function: FontColorTransferFunction::DARK_MODE_DEFAULT,
            ..TextOptions::default()
        };
        let size = [2048, 64];
        assert!(
            !atlas_rebuilt((size, 0.5, Some(&dark)), (size, 0.5, &dark)),
            "the same atlas keeps its galleys"
        );
        assert!(
            !atlas_rebuilt((size, 0.5, Some(&dark)), (size, 0.6, &dark)),
            "a growing atlas keeps its galleys"
        );
        assert!(
            atlas_rebuilt((size, 0.5, Some(&light)), (size, 0.5, &dark)),
            "new text options start a new atlas even at the same size and fill"
        );
        assert!(
            atlas_rebuilt((size, 0.5, Some(&dark)), (size, 0.2, &dark)),
            "a cleared atlas fills less"
        );
        assert!(
            atlas_rebuilt((size, 0.5, Some(&dark)), ([2048, 128], 0.5, &dark)),
            "a resized atlas"
        );
    }

    #[test]
    fn split_words_grow_from_their_seams() {
        assert_eq!(anchor(false, true, false), 1.0);
        assert_eq!(anchor(true, false, false), 0.0);
        assert_eq!(anchor(true, true, false), 0.5);
        assert_eq!(anchor(false, false, false), 0.5);
        assert_eq!(anchor(false, true, true), 0.0);
    }

    #[test]
    fn the_motion_boost_only_grows_and_lifts() {
        assert!((boosted_scale(1.04, 1.25) - 1.05).abs() < 1e-6);
        assert_eq!(boosted_scale(0.95, 1.25), 0.95);
        assert!((boosted_lift(-0.02, 1.25) + 0.025).abs() < 1e-6);
        assert_eq!(boosted_lift(0.01, 1.25), 0.01);
    }

    #[test]
    fn line_navigation_skips_backing_parts_and_respects_fade_and_offset() {
        let mut lyrics = key_lyrics();
        lyrics.lines = vec![
            crate::lyrics::Line::new(Some(5_000), "Lead (echo)"),
            crate::lyrics::Line::new(Some(12_000), "Next"),
        ];
        let timeline = Timeline::build(&lyrics, key_options());
        let step = |at, forward| adjacent_line(&timeline.lines, at, 200, true, forward);
        assert_eq!(step(0, true), Some(4_500));
        assert_eq!(step(4_500, true), Some(11_500));
        assert_eq!(step(11_500, false), Some(4_500));
        assert_eq!(step(11_500, true), None);
        assert_eq!(step(4_500, false), None);
    }

    fn key_lyrics() -> Lyrics {
        Lyrics {
            lines: vec![crate::lyrics::Line::new(Some(0), "hello")],
            synced: true,
            ..Lyrics::default()
        }
    }

    fn key_options() -> BuildOptions {
        BuildOptions {
            bloom: false,
            minimal: false,
            merge: crate::settings::SyllableMerge::Off,
            pace: false,
            notes: true,
            romanized: false,
            split_backing: true,
            alternate: false,
        }
    }

    fn key_config() -> Config {
        Config {
            bloom: false,
            minimal: false,
            blur: true,
            glow: true,
            background_pop: false,
            keep_overlapping: true,
            pace: false,
        }
    }

    fn key(lyrics: &Lyrics, options: &BuildOptions, config: &Config) -> u64 {
        lyrics_key(lyrics, "spotify:track:test", options, config)
    }

    #[test]
    fn the_layout_key_follows_the_lyrics_and_the_look() {
        let lyrics = key_lyrics();
        let mut options = key_options();
        let mut config = key_config();
        let first = key(&lyrics, &options, &config);
        assert_eq!(first, key(&lyrics, &options, &config));

        let mut changed = lyrics.clone();
        changed.lines[0].text = "goodbye".into();
        assert_ne!(first, key(&changed, &options, &config));

        let mut corrected = lyrics.clone();
        corrected.lines[0]
            .syllables
            .push(crate::lyrics::Syllable::default());
        let initial = key(&corrected, &options, &config);
        corrected.lines[0].syllables[0].end_ms = 625;
        assert_ne!(initial, key(&corrected, &options, &config));
        corrected.lines[0].opposite_aligned = true;
        assert_ne!(first, key(&corrected, &options, &config));

        let mut translated = lyrics.clone();
        translated.lines[0].translated = Some("bonjour".into());
        assert_ne!(first, key(&translated, &options, &config));

        let mut backing = lyrics.clone();
        backing.lines[0].background_translated = Some("oui".into());
        assert_ne!(first, key(&backing, &options, &config));

        options.notes = false;
        assert_ne!(first, key(&lyrics, &options, &config));
        options = key_options();

        config.glow = false;
        assert_ne!(first, key(&lyrics, &options, &config));
    }

    #[test]
    fn the_uri_is_part_of_the_layout_key() {
        let lyrics = key_lyrics();
        let options = key_options();
        let config = key_config();
        let first = lyrics_key(&lyrics, "spotify:track:one", &options, &config);
        assert_ne!(
            first,
            lyrics_key(&lyrics, "spotify:track:two", &options, &config)
        );
    }

    #[test]
    fn the_options_key_covers_the_view_options_and_style() {
        let options = key_options();
        let config = key_config();
        let base = options_key(&options, &config);
        assert_eq!(base, options_key(&options, &config));
        for changed in [
            options_key(
                &BuildOptions {
                    bloom: !options.bloom,
                    ..options
                },
                &config,
            ),
            options_key(
                &BuildOptions {
                    notes: !options.notes,
                    ..options
                },
                &config,
            ),
            options_key(
                &BuildOptions {
                    romanized: !options.romanized,
                    ..options
                },
                &config,
            ),
            options_key(
                &options,
                &Config {
                    glow: !config.glow,
                    ..config
                },
            ),
            options_key(
                &options,
                &Config {
                    background_pop: !config.background_pop,
                    ..config
                },
            ),
        ] {
            assert_ne!(base, changed);
        }
    }

    #[test]
    fn a_blurred_line_draws_only_its_shadow() {
        match shadow_only(0.8, 0.3) {
            (Fill::Solid(alpha), None) => assert_eq!(alpha, 0.8),
            _ => panic!("a crisp line is solid"),
        }
        match shadow_only(0.8, 0.4) {
            (Fill::None, Some((alpha, blur))) => {
                assert_eq!(alpha, 0.8);
                assert_eq!(blur, 0.4);
            }
            _ => panic!("a blurred line is shadow only"),
        }
    }

    #[test]
    fn the_wipe_runs_left_to_right_and_backwards_for_rtl() {
        match wipe(50.0, 100.0, 7.0, 1.0, 0.2, false, 0.0) {
            Fill::Wipe {
                along,
                lo,
                hi,
                left,
                right,
                vertical,
            } => {
                assert_eq!(along, 7.0);
                assert!((lo - 50.0).abs() < 1e-4 && (hi - 70.0).abs() < 1e-4);
                assert_eq!((left, right), (1.0, 0.2));
                assert!(!vertical);
            }
            _ => panic!("a word is filled by a wipe"),
        }
        match wipe(50.0, 100.0, 0.0, 1.0, 0.2, true, 0.0) {
            Fill::Wipe {
                lo,
                hi,
                left,
                right,
                ..
            } => {
                assert!((lo - 30.0).abs() < 1e-4 && (hi - 50.0).abs() < 1e-4);
                assert_eq!((left, right), (0.2, 1.0));
            }
            _ => panic!("a word is filled by a wipe"),
        }
    }

    fn inactive(state: State, lit: f32, opacity: f32) -> LineAnim {
        LineAnim {
            opacity,
            blur: 0.0,
            scale: 1.0,
            active: false,
            state,
            words: std::sync::Arc::new(Vec::new()),
            line_gradient: 0.0,
            line_glow: 0.0,
            lit,
            presence: 1.0,
            presence_goal: 1.0,
            group_scale: 1.0,
        }
    }

    #[test]
    fn inactive_lines_take_their_tone_from_the_style_and_state() {
        let config = key_config();
        assert_eq!(
            inactive_alpha(&config, &inactive(State::NotSung, 0.0, 1.0), false, 0.5),
            0.5
        );
        assert_eq!(
            inactive_alpha(&config, &inactive(State::Sung, 0.0, 1.0), false, 0.5),
            0.85,
            "a sung line keeps the bright tone"
        );
        assert_eq!(
            inactive_alpha(&config, &inactive(State::NotSung, 0.0, 1.0), true, 0.5),
            0.3,
            "background vocals dim by their own amount"
        );

        let bloom = Config {
            bloom: true,
            ..config
        };
        let lit = inactive_alpha(&bloom, &inactive(State::NotSung, 0.5, 1.0), false, 0.5);
        let dim = inactive_alpha(&bloom, &inactive(State::NotSung, 0.0, 1.0), false, 0.5);
        let bright = inactive_alpha(&bloom, &inactive(State::NotSung, 1.0, 1.0), false, 0.5);
        assert!(dim < lit && lit < bright);
        assert_eq!(
            inactive_alpha(&config, &inactive(State::Sung, 0.0, 2.0), false, 0.5),
            1.0,
            "the alpha stays in range"
        );
    }
}
