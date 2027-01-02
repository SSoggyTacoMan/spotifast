//! The playing song's cover handing over to the next song's, as Spicy
//! Lyrics does it (`NowBar.ts`, `.MediaImageContainer` in `ContentBox.css`):
//! the new cover slides in over the old one, from the right for a later song
//! and from the left for an earlier one, while the old one blurs behind a
//! mask; at 1.1 s the new cover becomes the resting one. The old cover stays
//! until a copy of the new one is on hand, so nothing waits on the network
//! midway.

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::emath::GuiRounding as _;
use egui::epaint::{Mesh, RectShape, Vertex, WHITE_UV};
use egui::load::SizedTexture;
use egui::{Color32, CornerRadius, Painter, Rect, pos2, vec2};

use super::motion::Bezier;
use crate::theme::{Icon, Palette};
use crate::ui::widgets;

/// Which way the song changed: on to a later one, or back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CoverDirection {
    #[default]
    Forward,
    Backward,
}

/// How long after Next or Previous a change of song is taken as theirs.
const SKIP_WINDOW: Duration = Duration::from_secs(3);

/// Which way a change of cover goes, given the last press of Next or
/// Previous and when it was: back right after Previous, otherwise forward,
/// as for Next, a song that ends and shuffle.
pub(crate) fn direction(skip: Option<(CoverDirection, Instant)>, now: Instant) -> CoverDirection {
    match skip {
        Some((direction, at)) if now.saturating_duration_since(at) < SKIP_WINDOW => direction,
        _ => CoverDirection::Forward,
    }
}

/// `.MB_anim_enter`: the slide, and its curve.
const SLIDE_S: f64 = 0.75;
const ENTER: Bezier = Bezier(0.835, -0.008, 0.149, 0.866);
/// `.fi_FromImage::before`'s opacity transition, CSS's default `ease`.
const BLUR_S: f64 = 0.85;
const CSS_EASE: Bezier = Bezier(0.25, 0.1, 0.25, 1.0);
/// When the new cover becomes the resting one.
const HANDOFF_S: f64 = 1.1;
/// The crossfade that takes the slide's place when less motion is asked for.
const FADE_S: f64 = 0.2;
/// `backdrop-filter: blur(12px)` on the old cover.
const BLUR: f32 = 12.0;
/// The mask over the blur, clear at one side and opaque from 40% across.
const MASK_RAMP: f32 = 0.4;
/// `.ti_ToImage { box-shadow: -20px 0 21px rgba(0, 0, 0, 0.14) }`.
const SHADOW_X: f32 = -20.0;
const SHADOW_BLUR: f32 = 21.0;
const SHADOW_ALPHA: f32 = 0.14;
/// How long the last song's cover stands in for one that is not ready, as
/// for the player bar's cover.
const HOLD_S: f64 = 2.0;
/// A place not drawn for this long was hidden: it shows the cover it shows
/// now as it is, without a change.
const GAP_S: f64 = 0.5;

/// A cover and the song it is shown for.
#[derive(Clone, Debug, PartialEq)]
struct Shown {
    url: Arc<str>,
    track: Arc<str>,
}

impl Shown {
    fn new(url: &str, track: &str) -> Self {
        Self {
            url: url.into(),
            track: track.into(),
        }
    }

    fn is(&self, url: &str) -> bool {
        *self.url == *url
    }
}

/// A cover coming in over the resting one.
#[derive(Clone, Debug)]
struct Incoming {
    cover: Shown,
    since: f64,
    direction: CoverDirection,
    reduced: bool,
}

impl Incoming {
    fn elapsed(&self, now: f64) -> f64 {
        (now - self.since).max(0.0)
    }

    fn handoff(&self) -> f64 {
        if self.reduced { FADE_S } else { HANDOFF_S }
    }

    /// How far it has come, from 0 to 1 in place: along the slide, or the
    /// crossfade's opacity.
    fn arrived(&self, now: f64) -> f32 {
        if self.reduced {
            (self.elapsed(now) / FADE_S).min(1.0) as f32
        } else {
            ENTER.ease((self.elapsed(now) / SLIDE_S) as f32)
        }
    }

    /// The old cover's blur, from 0 to 1.
    fn blur(&self, now: f64) -> f32 {
        if self.reduced {
            0.0
        } else {
            CSS_EASE.ease((self.elapsed(now) / BLUR_S) as f32)
        }
    }
}

/// A cover asked for that has no copy to draw yet.
#[derive(Clone, Debug)]
struct Waiting {
    cover: Shown,
    since: f64,
    direction: CoverDirection,
}

/// One place's cover from frame to frame.
#[derive(Clone, Debug, Default)]
struct CoverChange {
    resting: Option<Shown>,
    incoming: Option<Incoming>,
    waiting: Option<Waiting>,
    drawn: Option<f64>,
}

impl CoverChange {
    /// Takes the frame at `now`, which asks for `wanted`, a cover and its
    /// song; `ready` says whether a copy of that cover can be drawn.
    fn step(
        &mut self,
        wanted: Option<(&str, &str)>,
        ready: bool,
        now: f64,
        direction: CoverDirection,
        reduced: bool,
    ) {
        if self.drawn.is_none_or(|drawn| now - drawn > GAP_S) {
            *self = Self::default();
        }
        self.drawn = Some(now);
        let Some((url, track)) = wanted else {
            *self = Self {
                drawn: Some(now),
                ..Self::default()
            };
            return;
        };
        if let Some(incoming) = &mut self.incoming {
            incoming.reduced |= reduced;
        }
        if self
            .incoming
            .as_ref()
            .is_some_and(|incoming| incoming.elapsed(now) >= incoming.handoff())
        {
            self.resting = self.incoming.take().map(|incoming| incoming.cover);
        }
        if let Some(resting) = &mut self.resting
            && resting.is(url)
        {
            // Back to the resting cover, or another song with the same one.
            if *resting.track != *track {
                resting.track = track.into();
            }
            self.incoming = None;
            self.waiting = None;
            return;
        }
        if self
            .incoming
            .as_ref()
            .is_some_and(|incoming| incoming.cover.is(url))
        {
            self.waiting = None;
            return;
        }
        if !self
            .waiting
            .as_ref()
            .is_some_and(|waiting| waiting.cover.is(url))
        {
            self.waiting = Some(Waiting {
                cover: Shown::new(url, track),
                since: now,
                direction,
            });
        }
        if ready {
            let Some(Waiting {
                cover, direction, ..
            }) = self.waiting.take()
            else {
                return;
            };
            // The coming song's cover at another size takes its place as it
            // comes.
            if let Some(incoming) = &mut self.incoming
                && incoming.cover.track == cover.track
            {
                incoming.cover = cover;
                return;
            }
            let slides = self
                .resting
                .as_ref()
                .is_some_and(|resting| resting.track != cover.track);
            if !slides {
                // The first cover, or this song's at another size.
                self.resting = Some(cover);
                self.incoming = None;
                return;
            }
            // A quick second skip: a cover most of the way in stays as the
            // one the next slides over.
            if let Some(incoming) = self.incoming.take()
                && incoming.arrived(now) >= 0.5
            {
                self.resting = Some(incoming.cover);
            }
            self.incoming = Some(Incoming {
                cover,
                since: now,
                direction,
                reduced,
            });
        } else if self
            .waiting
            .as_ref()
            .is_some_and(|waiting| now - waiting.since >= HOLD_S)
        {
            // It never came: the old cover does not stand in for good.
            self.resting = None;
            self.incoming = None;
        }
    }
}

/// The cover a place shows, for [`paint`].
pub(super) struct Cover<'a> {
    /// Tells apart the places that show it.
    pub key: &'a str,
    /// The song it is shown for.
    pub track: &'a str,
    pub url: Option<&'a str>,
    /// The song's smaller artwork, shown while nothing else can be.
    pub small: Option<&'a str>,
    pub direction: CoverDirection,
}

/// Paints the playing song's cover in `rect`, rounded by `radius`, handing
/// over to the next song's as Spicy does.
pub(super) fn paint(
    ui: &egui::Ui,
    palette: &Palette,
    art: &crate::images::ArtLoader,
    cover: Cover<'_>,
    rect: Rect,
    radius: f32,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let id = egui::Id::unique(("cover-change", cover.key));
    let now = ui.input(|input| input.time);
    let reduced = crate::motion::reduced(ui.ctx());
    let rect = rect.round_to_pixels(ui.pixels_per_point());
    let wanted = cover
        .url
        .and_then(|url| widgets::cover_copy(ui, url, rect, art));
    let mut change: CoverChange = ui.ctx().data(|data| data.get_temp(id)).unwrap_or_default();
    change.step(
        cover.url.map(|url| (url, cover.track)),
        wanted.is_some(),
        now,
        cover.direction,
        reduced,
    );
    let copy = |url: &str| {
        if cover.url == Some(url) {
            wanted
        } else {
            widgets::ready_cover_copy(ui, url, rect, art)
        }
    };
    let painter = ui.painter();
    let resting = change
        .resting
        .as_ref()
        .and_then(|resting| copy(&resting.url))
        // A cover first asked for here, full screen's, is often on screen
        // already at another size.
        .or_else(|| {
            let small = cover.small.filter(|_| change.resting.is_none())?;
            widgets::nearest_copy(ui, small, rect, Some(art))
        });
    match resting {
        Some(texture) => paint_whole(painter, texture, rect, radius, Color32::WHITE),
        None => widgets::paint_cover_placeholder(ui, palette, rect, radius, Icon::Music),
    }
    if let Some(incoming) = &change.incoming {
        if let Some(texture) = copy(&incoming.cover.url) {
            paint_incoming(painter, resting, texture, rect, radius, incoming, now);
        }
        ui.ctx().request_repaint();
    } else if let Some(waiting) = &change.waiting
        && change.resting.is_some()
    {
        ui.ctx()
            .request_repaint_after_secs((HOLD_S - (now - waiting.since)).max(0.0) as f32);
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, change));
}

fn corner(radius: f32) -> u8 {
    radius.clamp(0.0, 127.0).round() as u8
}

fn paint_whole(painter: &Painter, texture: SizedTexture, rect: Rect, radius: f32, tint: Color32) {
    painter.add(
        RectShape::filled(rect, CornerRadius::same(corner(radius)), tint)
            .with_texture(texture.id, widgets::cover_uv(texture, rect)),
    );
}

/// The new cover partway in over `resting`, the old one's copy.
fn paint_incoming(
    painter: &Painter,
    resting: Option<SizedTexture>,
    texture: SizedTexture,
    rect: Rect,
    radius: f32,
    incoming: &Incoming,
    now: f64,
) {
    let arrived = incoming.arrived(now);
    if incoming.reduced {
        let tint = Color32::from_white_alpha((255.0 * arrived).round() as u8);
        paint_whole(painter, texture, rect, radius, tint);
        return;
    }
    if arrived >= 1.0 {
        paint_whole(painter, texture, rect, radius, Color32::WHITE);
        return;
    }
    let side = match incoming.direction {
        CoverDirection::Forward => 1.0,
        CoverDirection::Backward => -1.0,
    };
    if let Some(resting) = resting {
        paint_blur(painter, resting, rect, radius, incoming.blur(now), side);
    }
    let width = rect.width();
    let offset = side * (1.0 - arrived) * width;
    if offset.abs() >= width {
        return;
    }
    // The part of the sliding cover inside `rect`, and its leading edge.
    let uv = widgets::cover_uv(texture, rect);
    let shown = 1.0 - offset.abs() / width;
    let (visible, uv, edge) = if side > 0.0 {
        let left = rect.left() + offset;
        (
            Rect::from_min_max(pos2(left, rect.top()), rect.max),
            Rect::from_min_max(uv.min, pos2(uv.min.x + uv.width() * shown, uv.max.y)),
            left,
        )
    } else {
        let right = rect.right() + offset;
        (
            Rect::from_min_max(rect.min, pos2(right, rect.bottom())),
            Rect::from_min_max(pos2(uv.max.x - uv.width() * shown, uv.min.y), uv.max),
            right,
        )
    };
    paint_shadow(painter, rect, radius, edge, side);
    // The leading corners square off once the edge is past the rounding.
    let lead = if radius > 0.0 {
        corner(radius * (1.0 - offset.abs() / radius).clamp(0.0, 1.0))
    } else {
        0
    };
    let trail = corner(radius);
    let corners = if side > 0.0 {
        CornerRadius {
            nw: lead,
            sw: lead,
            ne: trail,
            se: trail,
        }
    } else {
        CornerRadius {
            nw: trail,
            sw: trail,
            ne: lead,
            se: lead,
        }
    };
    painter.add(RectShape::filled(visible, corners, Color32::WHITE).with_texture(texture.id, uv));
}

/// Where the blur's taps sit, in multiples of [`BLUR`]: a ring on the axes
/// and a wider one on the diagonals, close to a Gaussian's spread.
const TAPS: [(f32, f32); 8] = [
    (1.0, 0.0),
    (-1.0, 0.0),
    (0.0, 1.0),
    (0.0, -1.0),
    (1.2, 1.2),
    (-1.2, 1.2),
    (1.2, -1.2),
    (-1.2, -1.2),
];

/// The old cover's blur, `strength` of the way in, behind a mask clear on
/// the side away from the one the new cover comes from (`side` 1 for the
/// right) and opaque from 40% across. Without a blur filter here it is an
/// average of shifted copies, each drawn over the last at the weight that
/// keeps the average even.
fn paint_blur(
    painter: &Painter,
    texture: SizedTexture,
    rect: Rect,
    radius: f32,
    strength: f32,
    side: f32,
) {
    if strength <= 0.0 {
        return;
    }
    let uv = widgets::cover_uv(texture, rect);
    let across = |x: f32| (x - rect.left()) / rect.width();
    let mask = |x: f32| {
        let from = if side > 0.0 {
            across(x)
        } else {
            1.0 - across(x)
        };
        (from / MASK_RAMP).min(1.0)
    };
    let ramp: Vec<f32> = (1..8)
        .map(|stop| stop as f32 / 8.0 * MASK_RAMP)
        .chain([MASK_RAMP])
        .map(|t| {
            let t = if side > 0.0 { t } else { 1.0 - t };
            rect.left() + t * rect.width()
        })
        .collect();
    let taps = TAPS.len() as f32;
    for (k, (dx, dy)) in TAPS.into_iter().enumerate() {
        let shift = vec2(
            dx * BLUR / rect.width() * uv.width(),
            dy * BLUR / rect.height() * uv.height(),
        );
        let weight = |x: f32| {
            let a = strength * mask(x);
            let alpha = (a / taps) / (1.0 - a + a * (k + 1) as f32 / taps);
            Color32::from_white_alpha((255.0 * alpha).round() as u8)
        };
        painter.add(columns(
            rect,
            radius,
            (rect.left(), rect.right()),
            ramp.iter().copied(),
            weight,
            Some((texture.id, uv.translate(shift))),
        ));
    }
}

/// The sliding cover's shadow, cast ahead of its leading `edge` inside
/// `rect`, as Spicy Mobile draws its visible part.
fn paint_shadow(painter: &Painter, rect: Rect, radius: f32, edge: f32, side: f32) {
    let outer = edge + side * (SHADOW_X - SHADOW_BLUR / 2.0);
    let inner = edge + side * (SHADOW_X + SHADOW_BLUR / 2.0).min(0.0);
    let (from, to) = if side > 0.0 {
        (outer.max(rect.left()), edge.min(rect.right()))
    } else {
        (edge.max(rect.left()), outer.min(rect.right()))
    };
    if to - from < 0.5 {
        return;
    }
    let shade = |x: f32| {
        let t = ((x - outer) / (inner - outer)).clamp(0.0, 1.0);
        Color32::from_black_alpha((255.0 * SHADOW_ALPHA * t).round() as u8)
    };
    painter.add(columns(rect, radius, (from, to), [inner], shade, None));
}

/// A mesh over the part of `rect`, rounded by `radius`, between the two
/// `span` positions across: columns cut at `cuts` and along the corners'
/// curves, each edge shaded by `shade(x)`. `texture` lays its coordinates
/// over the whole of `rect`.
fn columns(
    rect: Rect,
    radius: f32,
    (from, to): (f32, f32),
    cuts: impl IntoIterator<Item = f32>,
    shade: impl Fn(f32) -> Color32,
    texture: Option<(egui::TextureId, Rect)>,
) -> Mesh {
    const CURVE: usize = 8;
    let r = radius
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0);
    let mut xs: Vec<f32> = cuts
        .into_iter()
        .chain((0..=CURVE).flat_map(|i| {
            let along = r * i as f32 / CURVE as f32;
            [rect.left() + along, rect.right() - along]
        }))
        .filter(|x| *x > from && *x < to)
        .chain([from, to])
        .collect();
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let inset = |x: f32| {
        let d = (rect.left() + r - x)
            .max(x - (rect.right() - r))
            .clamp(0.0, r);
        r - (r * r - d * d).max(0.0).sqrt()
    };
    let mut mesh = texture.map_or_else(Mesh::default, |(id, _)| Mesh::with_texture(id));
    for (column, &x) in xs.iter().enumerate() {
        let dy = inset(x);
        let color = shade(x);
        for y in [rect.top() + dy, rect.bottom() - dy] {
            let uv = texture.map_or(WHITE_UV, |(_, uv)| {
                pos2(
                    uv.min.x + uv.width() * (x - rect.left()) / rect.width(),
                    uv.min.y + uv.height() * (y - rect.top()) / rect.height(),
                )
            });
            mesh.vertices.push(Vertex {
                pos: pos2(x, y),
                uv,
                color,
            });
        }
        if column > 0 {
            let i = column as u32 * 2;
            mesh.add_triangle(i - 2, i - 1, i + 1);
            mesh.add_triangle(i - 2, i + 1, i);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use CoverDirection::{Backward, Forward};

    const A: &str = "https://i.scdn.co/image/a";
    const B: &str = "https://i.scdn.co/image/b";
    const C: &str = "https://i.scdn.co/image/c";

    /// One frame at `now` asking for `url`, song `track`'s cover, going
    /// forward with full motion.
    fn frame(change: &mut CoverChange, now: f64, url: &str, track: &str, ready: bool) {
        change.step(Some((url, track)), ready, now, Forward, false);
    }

    /// A place that has shown song one's cover `A` since `now`.
    fn resting_on_a(now: f64) -> CoverChange {
        let mut change = CoverChange::default();
        frame(&mut change, now, A, "one", true);
        change
    }

    fn resting(change: &CoverChange) -> Option<&str> {
        change.resting.as_ref().map(|shown| &*shown.url)
    }

    fn incoming(change: &CoverChange) -> Option<&str> {
        change
            .incoming
            .as_ref()
            .map(|incoming| &*incoming.cover.url)
    }

    #[test]
    fn previous_goes_back_and_everything_else_forward() {
        let now = Instant::now();
        let back = Some((Backward, now));
        assert_eq!(direction(back, now), Backward);
        assert_eq!(direction(back, now + Duration::from_secs(2)), Backward);
        assert_eq!(
            direction(back, now + SKIP_WINDOW),
            Forward,
            "a song that ends long after Previous moves on"
        );
        assert_eq!(direction(Some((Forward, now)), now), Forward);
        assert_eq!(direction(None, now), Forward, "unknown");
    }

    #[test]
    fn the_old_cover_stays_until_the_new_one_is_ready() {
        let mut change = resting_on_a(10.0);
        frame(&mut change, 10.1, B, "two", false);
        frame(&mut change, 10.4, B, "two", false);
        assert_eq!(resting(&change), Some(A));
        assert_eq!(incoming(&change), None, "nothing slides in before a copy");
        frame(&mut change, 10.6, B, "two", true);
        assert_eq!(resting(&change), Some(A));
        assert_eq!(incoming(&change), Some(B));
        assert_eq!(
            change.incoming.as_ref().map(|incoming| incoming.since),
            Some(10.6),
            "the slide starts once the copy is there"
        );
    }

    #[test]
    fn the_new_cover_takes_over_at_1_1_seconds() {
        let mut change = resting_on_a(10.0);
        frame(&mut change, 10.25, B, "two", true);
        let entering = change.incoming.clone().expect("B slides in");
        assert!(entering.arrived(10.25) < 0.01);
        assert!(entering.arrived(10.25 + SLIDE_S / 2.0) < 0.9);
        assert_eq!(entering.arrived(10.25 + SLIDE_S), 1.0);
        assert!(
            entering.blur(10.25 + SLIDE_S) < 1.0,
            "the blur takes longer"
        );
        assert!((entering.blur(10.25 + BLUR_S) - 1.0).abs() < 1e-3);
        for now in [10.5, 10.75, 11.0, 11.25] {
            frame(&mut change, now, B, "two", true);
            assert_eq!(resting(&change), Some(A), "still handing over at {now}");
        }
        frame(&mut change, 11.375, B, "two", true);
        assert_eq!(resting(&change), Some(B));
        assert_eq!(incoming(&change), None);
    }

    #[test]
    fn the_direction_is_the_one_when_the_song_changed() {
        let mut change = resting_on_a(10.0);
        change.step(Some((B, "two")), false, 10.1, Backward, false);
        change.step(Some((B, "two")), true, 10.2, Forward, false);
        assert_eq!(
            change.incoming.map(|incoming| incoming.direction),
            Some(Backward)
        );
    }

    #[test]
    fn the_same_artwork_does_not_slide() {
        let mut change = resting_on_a(10.0);
        frame(&mut change, 10.1, A, "two", true);
        assert_eq!(incoming(&change), None, "another song on the same album");
        assert_eq!(
            change.resting.as_ref().map(|shown| &*shown.track),
            Some("two")
        );
        frame(&mut change, 10.2, B, "two", true);
        assert_eq!(
            resting(&change),
            Some(B),
            "the same song's cover at another size"
        );
        assert_eq!(incoming(&change), None);
    }

    #[test]
    fn a_first_cover_and_one_after_a_gap_appear_as_they_are() {
        let mut change = CoverChange::default();
        frame(&mut change, 5.0, A, "one", false);
        assert_eq!(resting(&change), None);
        frame(&mut change, 5.1, A, "one", true);
        assert_eq!(resting(&change), Some(A));
        assert_eq!(incoming(&change), None);
        frame(&mut change, 5.1 + GAP_S + 0.1, B, "two", true);
        assert_eq!(resting(&change), Some(B), "the place was hidden");
        assert_eq!(incoming(&change), None);
    }

    #[test]
    fn a_cover_that_never_comes_gives_up_the_old_one() {
        let mut change = resting_on_a(10.0);
        for step in 1..=25 {
            frame(&mut change, 10.0 + f64::from(step) * 0.1, B, "two", false);
        }
        assert_eq!(resting(&change), None);
        frame(&mut change, 12.6, B, "two", true);
        assert_eq!(resting(&change), Some(B));
        assert_eq!(incoming(&change), None, "late, it simply appears");
    }

    #[test]
    fn a_quick_second_skip_slides_over_what_is_most_of_the_way_in() {
        let mut change = resting_on_a(10.0);
        frame(&mut change, 10.1, B, "two", true);
        frame(&mut change, 10.2, C, "three", true);
        assert_eq!(resting(&change), Some(A), "B had barely moved");
        assert_eq!(incoming(&change), Some(C));
        frame(&mut change, 10.3, B, "two", true);
        frame(&mut change, 10.6, B, "two", true);
        frame(&mut change, 10.9, C, "three", true);
        assert_eq!(resting(&change), Some(B), "B was most of the way in");
        assert_eq!(incoming(&change), Some(C));
    }

    #[test]
    fn going_back_to_the_resting_cover_stops_the_change() {
        let mut change = resting_on_a(10.0);
        frame(&mut change, 10.1, B, "two", true);
        change.step(Some((A, "one")), true, 10.2, Backward, false);
        assert_eq!(resting(&change), Some(A));
        assert_eq!(incoming(&change), None);
    }

    #[test]
    fn less_motion_crossfades_briefly() {
        let mut change = resting_on_a(10.0);
        change.step(Some((B, "two")), true, 10.1, Forward, true);
        let fading = change.incoming.clone().expect("B fades in");
        assert_eq!(fading.blur(10.15), 0.0);
        assert!((fading.arrived(10.2) - 0.5).abs() < 1e-3);
        change.step(Some((B, "two")), true, 10.35, Forward, true);
        assert_eq!(resting(&change), Some(B));
        // Turned on midway, a slide ends as the crossfade would.
        let mut change = resting_on_a(10.0);
        frame(&mut change, 10.1, B, "two", true);
        change.step(Some((B, "two")), true, 10.4, Forward, true);
        assert_eq!(resting(&change), Some(B));
    }

    #[test]
    fn a_song_without_art_shows_none() {
        let mut change = resting_on_a(10.0);
        change.step(None, false, 10.1, Forward, false);
        assert_eq!(resting(&change), None);
    }

    #[test]
    fn the_columns_follow_the_rounded_corners() {
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let mesh = columns(rect, 10.0, (0.0, 100.0), [40.0], |_| Color32::WHITE, None);
        let top = |x: f32| {
            mesh.vertices
                .iter()
                .find(|vertex| (vertex.pos.x - x).abs() < 1e-3 && vertex.pos.y < 50.0)
                .map(|vertex| vertex.pos.y)
        };
        assert_eq!(top(0.0), Some(10.0), "where the corner starts");
        assert_eq!(top(10.0), Some(0.0), "past the rounding");
        assert_eq!(top(40.0), Some(0.0));
        assert_eq!(top(100.0), Some(10.0));
        assert_eq!(mesh.indices.len(), (mesh.vertices.len() / 2 - 1) * 6);
    }
}
