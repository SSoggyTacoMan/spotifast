//! The transport glyphs in motion, ported from Spicy Lyrics Mobile's
//! `TransportGlyphs.kt` (AGPL-3.0): play turning into pause (each half of
//! the triangle becomes a bar) and the skip glyph's triangles moving on.
//! Only the frames between rest states are drawn here; at rest the buttons
//! paint the real SVGs in `assets/icons`, whose 24-unit grid this module
//! shares, or on macOS the SF Symbols drawn as tall (`symbols.rs`).

use egui::{Color32, Pos2, Rect, Shape, Stroke, pos2};

/// Spicy's play triangle, 18 x 20, and its pause bars, 15 x 20, are drawn
/// at this scale in `play-filled.svg` and `pause-filled.svg`.
const TRANSPORT_SCALE: f32 = 0.85;
/// Where those SVGs put each frame's top left corner on the 24 grid.
const PLAY_AT: (f32, f32) = (5.35, 3.5);
const PAUSE_AT: (f32, f32) = (5.625, 3.5);
/// The corner radius of the moving shapes, in Spicy's units.
const CORNER: f32 = 1.6;

/// The triangle split down the middle, each half as four corners: top
/// left, top right, bottom right, bottom left. The left half reaches a
/// little past the middle, so the halves overlap and no seam shows.
const PLAY_HALVES: [[(f32, f32); 4]; 2] = [
    [(0.1, 0.0), (9.6, 5.4), (9.6, 14.6), (0.1, 20.0)],
    [(9.0, 5.1), (17.9, 10.0), (17.9, 10.0), (9.0, 14.9)],
];
/// The two bars, corner for corner with the halves above.
const PAUSE_BARS: [[(f32, f32); 4]; 2] = [
    [(0.0, 0.0), (6.06, 0.0), (6.06, 20.0), (0.0, 20.0)],
    [(8.95, 0.0), (15.0, 0.0), (15.0, 20.0), (8.95, 20.0)],
];

/// The skip glyph, 35 x 20, across 22 units of the 24 grid, centred
/// (`skip-forward-filled.svg`).
const SKIP_SCALE: f32 = 22.0 / 35.0;
const SKIP_AT: (f32, f32) = (1.0, 12.0 - 10.0 * SKIP_SCALE);
/// Where the second triangle starts in the skip glyph, and one triangle's
/// width.
const SKIP_HALF: f32 = 17.475;
const TRIANGLE_WIDTH: f32 = 17.9;
/// How far the front triangle drifts while it shrinks away.
const LEAVE_SHIFT: f32 = 7.0;
/// One skip triangle's corners in its own 17.9 x 20 frame.
const TRIANGLE: [(f32, f32); 3] = [(0.106, 0.0), (17.894, 10.0), (0.106, 20.0)];

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The two shapes of the play/pause morph at `pause` (0 play, 1 pause), as
/// corners on the 24 grid, before rounding.
pub(crate) fn play_pause_corners(pause: f32) -> [[Pos2; 4]; 2] {
    let t = pause.clamp(0.0, 1.0);
    std::array::from_fn(|half| {
        std::array::from_fn(|corner| {
            let (px, py) = PLAY_HALVES[half][corner];
            let (bx, by) = PAUSE_BARS[half][corner];
            pos2(
                lerp(
                    PLAY_AT.0 + px * TRANSPORT_SCALE,
                    PAUSE_AT.0 + bx * TRANSPORT_SCALE,
                    t,
                ),
                lerp(
                    PLAY_AT.1 + py * TRANSPORT_SCALE,
                    PAUSE_AT.1 + by * TRANSPORT_SCALE,
                    t,
                ),
            )
        })
    })
}

/// One triangle of the skip glyph in motion: its left edge in the glyph's
/// 35 x 20 frame, its scale about its own centre, and its opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Triangle {
    pub x: f32,
    pub scale: f32,
    pub alpha: f32,
}

/// The skip glyph's triangles `progress` (0 to 1) through a skip: the back
/// one slides into the front's place, the front one drifts ahead as it
/// shrinks and fades, and a new one grows in behind.
pub(crate) fn skip_triangles(progress: f32) -> [Triangle; 3] {
    let p = progress.clamp(0.0, 1.0);
    [
        Triangle {
            x: lerp(0.0, SKIP_HALF, p),
            scale: 1.0,
            alpha: 1.0,
        },
        Triangle {
            x: SKIP_HALF + LEAVE_SHIFT * p,
            scale: 1.0 - p,
            alpha: 1.0 - p,
        },
        Triangle {
            x: 0.0,
            scale: p,
            alpha: p,
        },
    ]
}

/// The corners of `triangle` on the 24 grid, mirrored for a skip back.
fn triangle_corners(triangle: Triangle, forward: bool) -> [Pos2; 3] {
    let centre = (TRIANGLE_WIDTH / 2.0, 10.0);
    TRIANGLE.map(|(x, y)| {
        let x = triangle.x + centre.0 + (x - centre.0) * triangle.scale;
        let y = centre.1 + (y - centre.1) * triangle.scale;
        let gx = SKIP_AT.0 + x * SKIP_SCALE;
        pos2(
            if forward { gx } else { 24.0 - gx },
            SKIP_AT.1 + y * SKIP_SCALE,
        )
    })
}

/// A convex polygon with its corners rounded the way Android's (and
/// Skia's) corner path effect does it: each corner becomes a quadratic
/// curve through it, starting `radius` along each side, or halfway along a
/// shorter side. Repeated corners count once.
pub(crate) fn rounded(corners: &[Pos2], radius: f32) -> Vec<Pos2> {
    let mut points: Vec<Pos2> = Vec::with_capacity(corners.len());
    for &corner in corners {
        if points
            .last()
            .is_none_or(|last| last.distance(corner) > 1e-4)
        {
            points.push(corner);
        }
    }
    if points.len() > 1 && points[0].distance(points[points.len() - 1]) <= 1e-4 {
        points.pop();
    }
    if points.len() < 3 || radius <= 0.0 {
        return points;
    }
    const STEPS: usize = 6;
    let n = points.len();
    let mut out = Vec::with_capacity(n * (STEPS + 1));
    for i in 0..n {
        let corner = points[i];
        let prev = points[(i + n - 1) % n];
        let next = points[(i + 1) % n];
        let toward = |other: Pos2| {
            let side = other - corner;
            let length = side.length();
            corner + side * (radius.min(length / 2.0) / length)
        };
        let (start, end) = (toward(prev), toward(next));
        for step in 0..=STEPS {
            let t = step as f32 / STEPS as f32;
            let a = start.lerp(corner, t);
            let b = corner.lerp(end, t);
            out.push(a.lerp(b, t));
        }
    }
    out
}

/// Maps a point on the 24 grid into `square`, the icon's own box.
fn place(square: Rect, point: Pos2) -> Pos2 {
    square.min + point.to_vec2() * (square.width() / 24.0)
}

/// The play/pause glyph at `pause`, filled `colour` in `square`.
pub(crate) fn play_pause_shapes(square: Rect, pause: f32, colour: Color32) -> Vec<Shape> {
    let unit = square.width() / 24.0;
    play_pause_corners(pause)
        .into_iter()
        .map(|half| {
            let points = rounded(
                &half.map(|p| place(square, p)),
                CORNER * TRANSPORT_SCALE * unit,
            );
            Shape::convex_polygon(points, colour, Stroke::NONE)
        })
        .collect()
}

/// The skip glyph `progress` through a skip, filled `colour` in `square`.
pub(crate) fn skip_shapes(
    square: Rect,
    progress: f32,
    forward: bool,
    colour: Color32,
) -> Vec<Shape> {
    let unit = square.width() / 24.0;
    skip_triangles(progress)
        .into_iter()
        .filter(|triangle| triangle.scale > 0.0 && triangle.alpha > 0.0)
        .map(|triangle| {
            let corners = triangle_corners(triangle, forward).map(|p| place(square, p));
            let radius = CORNER * SKIP_SCALE * triangle.scale * unit;
            Shape::convex_polygon(
                rounded(&corners, radius),
                colour.gamma_multiply(triangle.alpha),
                Stroke::NONE,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Pos2, b: Pos2) -> bool {
        a.distance(b) < 1e-3
    }

    /// At rest the morph's shapes sit where the SVGs draw: the halves span
    /// the play triangle's box, and the bars are the pause glyph's.
    #[test]
    fn the_morph_starts_on_play_and_ends_on_pause() {
        let play = play_pause_corners(0.0);
        assert!(close(play[0][0], pos2(5.35 + 0.085, 3.5)));
        assert!(close(play[1][1], pos2(5.35 + 17.9 * 0.85, 12.0)));
        assert!(close(play[0][3], pos2(5.35 + 0.085, 20.5)));
        let pause = play_pause_corners(1.0);
        assert!(close(pause[0][0], pos2(5.625, 3.5)));
        assert!(close(pause[0][2], pos2(5.625 + 6.06 * 0.85, 20.5)));
        assert!(close(pause[1][1], pos2(5.625 + 15.0 * 0.85, 3.5)));
        // Halfway, every corner is halfway.
        let mid = play_pause_corners(0.5);
        let pairs = play.iter().flatten().zip(pause.iter().flatten());
        for (got, (from, to)) in mid.iter().flatten().zip(pairs) {
            assert!(close(*got, from.lerp(*to, 0.5)));
        }
        // Out of range clamps.
        assert_eq!(play_pause_corners(-1.0), play);
        assert_eq!(play_pause_corners(2.0), pause);
    }

    /// The pause glyph is 12.75 units wide and centred on the grid.
    #[test]
    fn the_pause_bars_are_centred() {
        let pause = play_pause_corners(1.0);
        let left = pause[0][0].x;
        let right = pause[1][1].x;
        assert!(((left + right) / 2.0 - 12.0).abs() < 1e-3);
    }

    /// At 0 and 1 the skip glyph is two whole triangles side by side; half
    /// way, the new one is half grown and the leaving one half gone.
    #[test]
    fn skip_triangles_cycle_from_rest_to_rest() {
        let start = skip_triangles(0.0);
        assert_eq!(start[0].x, 0.0);
        assert_eq!((start[1].x, start[1].scale), (SKIP_HALF, 1.0));
        assert_eq!(start[2].scale, 0.0);
        let end = skip_triangles(1.0);
        assert_eq!(end[0].x, SKIP_HALF);
        assert_eq!((end[1].scale, end[1].alpha), (0.0, 0.0));
        assert_eq!((end[2].x, end[2].scale, end[2].alpha), (0.0, 1.0, 1.0));
        let mid = skip_triangles(0.5);
        assert!((mid[0].x - SKIP_HALF / 2.0).abs() < 1e-4);
        assert_eq!((mid[1].alpha, mid[2].alpha), (0.5, 0.5));
        assert!((mid[1].x - (SKIP_HALF + 3.5)).abs() < 1e-4);
    }

    /// A skip back is the forward glyph mirrored about the grid's middle.
    #[test]
    fn a_skip_back_mirrors_the_forward_glyph() {
        let triangle = skip_triangles(0.3)[0];
        let forward = triangle_corners(triangle, true);
        let back = triangle_corners(triangle, false);
        for (f, b) in forward.iter().zip(back) {
            assert!((f.x + b.x - 24.0).abs() < 1e-4);
            assert!((f.y - b.y).abs() < 1e-4);
        }
        // The resting glyph spans the 22 units the SVG does.
        let rest = skip_triangles(0.0);
        let left = triangle_corners(rest[0], true)[0].x;
        let right = triangle_corners(rest[1], true)[1].x;
        assert!(left > 1.0 && left < 1.1, "{left}");
        // Two whole triangles reach 35.37 of the glyph's 35 units, as
        // Mobile's moving frames do; at rest the SVG is drawn instead.
        assert!(right > 22.9 && right < 23.3, "{right}");
    }

    /// Rounding keeps a corner's curve inside the shape's box, starts it a
    /// radius along each side, and reads a repeated corner once.
    #[test]
    fn rounding_stays_inside_and_skips_repeated_corners() {
        let square = [
            pos2(0.0, 0.0),
            pos2(10.0, 0.0),
            pos2(10.0, 10.0),
            pos2(0.0, 10.0),
        ];
        let points = rounded(&square, 2.0);
        assert_eq!(points.len(), 4 * 7);
        assert!(
            points
                .iter()
                .all(|p| (0.0..=10.0).contains(&p.x) && (0.0..=10.0).contains(&p.y))
        );
        assert!(close(points[0], pos2(0.0, 2.0)));
        assert!(close(points[6], pos2(2.0, 0.0)));
        assert!(
            !points.iter().any(|p| close(*p, pos2(0.0, 0.0))),
            "the corner is cut"
        );
        // The play triangle's right half repeats its tip.
        let tip = rounded(&play_pause_corners(0.0)[1], 1.0);
        assert_eq!(tip.len(), 3 * 7);
        // A side shorter than two radii rounds from its middle.
        let thin = rounded(
            &[
                pos2(0.0, 0.0),
                pos2(1.0, 0.0),
                pos2(1.0, 10.0),
                pos2(0.0, 10.0),
            ],
            2.0,
        );
        assert!(close(thin[6], pos2(0.5, 0.0)));
    }
}
