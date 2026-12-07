//! Continuous corners: the squircle Apple cuts its surfaces to, in place of
//! the circular arc egui rounds a rectangle with.
//!
//! A circular corner meets its straight edge with a jump in curvature, from
//! none to all of it, and the eye reads that jump as a hard shoulder. Here
//! each corner is a quarter superellipse, `|x|ⁿ + |y|ⁿ = 1` with `n` of
//! [`EXPONENT`], whose curvature ramps in from the edge. It reaches further
//! along each edge than the circle of the same radius but cuts the diagonal
//! exactly as deep, so a card keeps the size of corner it had and only loses
//! the shoulder. A rectangle too small for the full curve gets a squircle
//! pill. The idea comes from BitChord's `ContinuousCornerShape.kt` and
//! `SquirclePillShape.kt`.

use egui::{Color32, Pos2, Rect, Shape, Stroke, Vec2, vec2};

/// The superellipse's exponent. 2 would be the circle; higher is squarer.
pub const EXPONENT: f32 = 4.0;

/// Points per corner, ends included. Enough that no facet shows at the
/// largest radius the interface uses.
const STEPS: usize = 12;

/// How far along each edge a corner reaches, for `radius`, so that its
/// diagonal is cut as deep as a circle of that radius cuts it: a circle
/// takes `r(√2 − 1)` off the diagonal, the superellipse `a√2(1 − 2^(−1/n))`.
fn reach(radius: f32) -> f32 {
    let circle = std::f32::consts::SQRT_2 - 1.0;
    let squircle = std::f32::consts::SQRT_2 * (1.0 - 2f32.powf(-1.0 / EXPONENT));
    radius * circle / squircle
}

/// The corner's reach in `rect` for `radius`, held to half its shorter side.
fn extent(rect: Rect, radius: f32) -> f32 {
    reach(radius.max(0.0))
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0)
        .max(0.0)
}

/// One corner's curve, from its point on the edge it is entered by to its
/// point on the edge it leaves by. `corner` is the rectangle's corner,
/// `inward` points into the rectangle along both axes (each ±1), and
/// `vertical_first` says whether the curve starts on the vertical edge.
fn corner(
    corner: Pos2,
    inward: Vec2,
    reach: f32,
    vertical_first: bool,
) -> impl Iterator<Item = Pos2> {
    let power = 2.0 / EXPONENT;
    (0..STEPS).map(move |step| {
        let mut angle = step as f32 / (STEPS - 1) as f32 * std::f32::consts::FRAC_PI_2;
        if !vertical_first {
            angle = std::f32::consts::FRAC_PI_2 - angle;
        }
        // From the corner: `along_x` in from the vertical edge, `along_y`
        // in from the horizontal one.
        // `cos(π/2)` comes out a hair below zero in floats, and a negative
        // to a fractional power is NaN.
        let along_x = reach * (1.0 - angle.cos().max(0.0).powf(power));
        let along_y = reach * (1.0 - angle.sin().max(0.0).powf(power));
        corner + vec2(along_x * inward.x, along_y * inward.y)
    })
}

/// The outline of `rect` with continuous corners of `radius`, clockwise
/// from the top-left corner. A radius of zero is the rectangle itself.
pub fn outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let reach = extent(rect, radius);
    if reach <= 0.0 {
        return vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
    }
    let mut points = Vec::with_capacity(STEPS * 4);
    points.extend(corner(rect.left_top(), vec2(1.0, 1.0), reach, true));
    points.extend(corner(rect.right_top(), vec2(-1.0, 1.0), reach, false));
    points.extend(corner(rect.right_bottom(), vec2(-1.0, -1.0), reach, true));
    points.extend(corner(rect.left_bottom(), vec2(1.0, -1.0), reach, false));
    points.dedup();
    points
}

/// `rect` filled with `fill` and continuous corners of `radius`.
pub fn filled(rect: Rect, radius: f32, fill: Color32) -> Shape {
    Shape::convex_polygon(outline(rect, radius), fill, Stroke::NONE)
}

/// Paints `around` over the parts of `rect` outside its continuous corners
/// of `radius`, so whatever was drawn inside ends in a card.
pub fn mask_corners(painter: &egui::Painter, rect: Rect, radius: f32, around: Color32) {
    let reach = extent(rect, radius);
    if reach <= 0.0 {
        return;
    }
    let corners = [
        (rect.left_top(), vec2(1.0, 1.0)),
        (rect.right_top(), vec2(-1.0, 1.0)),
        (rect.left_bottom(), vec2(1.0, -1.0)),
        (rect.right_bottom(), vec2(-1.0, -1.0)),
    ];
    let mut mesh = egui::Mesh::default();
    for (at, inward) in corners {
        let first = mesh.vertices.len() as u32;
        mesh.colored_vertex(at, around);
        for point in corner(at, inward, reach, true) {
            mesh.colored_vertex(point, around);
        }
        for step in 0..(STEPS - 1) as u32 {
            mesh.add_triangle(first, first + 1 + step, first + 2 + step);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A point inside `rect` with continuous corners of `radius`, for tests and
/// hit testing.
#[cfg(test)]
fn inside(rect: Rect, radius: f32, point: Pos2) -> bool {
    if !rect.expand(1e-3).contains(point) {
        return false;
    }
    let reach = extent(rect, radius);
    if reach <= 0.0 {
        return true;
    }
    // Distance into the nearest corner's square, from its centre.
    let dx = (reach - (point.x - rect.left()).min(rect.right() - point.x)).max(0.0) / reach;
    let dy = (reach - (point.y - rect.top()).min(rect.bottom() - point.y)).max(0.0) / reach;
    dx.powf(EXPONENT) + dy.powf(EXPONENT) <= 1.0 + 1e-3
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    const CARD: Rect = Rect {
        min: pos2(10.0, 20.0),
        max: pos2(310.0, 220.0),
    };

    #[test]
    fn every_point_is_a_number() {
        for radius in [1.0, 10.0, 1000.0] {
            for point in outline(CARD, radius) {
                assert!(point.x.is_finite() && point.y.is_finite(), "{point:?}");
            }
        }
    }

    #[test]
    fn no_radius_is_the_rectangle() {
        assert_eq!(
            outline(CARD, 0.0),
            vec![
                CARD.left_top(),
                CARD.right_top(),
                CARD.right_bottom(),
                CARD.left_bottom()
            ]
        );
    }

    #[test]
    fn the_outline_stays_in_the_rectangle_and_on_its_curve() {
        for radius in [4.0, 10.0, 40.0, 500.0] {
            let points = outline(CARD, radius);
            assert!(points.len() >= 4 * (STEPS - 1));
            for point in &points {
                assert!(CARD.expand(1e-3).contains(*point), "{point:?} for {radius}");
                assert!(inside(CARD, radius, *point), "{point:?} for {radius}");
            }
        }
    }

    #[test]
    fn the_outline_is_symmetric() {
        let points = outline(CARD, 10.0);
        let centre = CARD.center();
        for point in &points {
            let mirrored = pos2(2.0 * centre.x - point.x, point.y);
            assert!(
                points.iter().any(|other| other.distance(mirrored) < 1e-3),
                "{point:?} has no mirror"
            );
        }
    }

    #[test]
    fn the_diagonal_is_cut_as_deep_as_the_circle_cuts_it() {
        let radius = 10.0;
        // The circle's corner, on the diagonal from the top-left corner.
        let depth = radius * (std::f32::consts::SQRT_2 - 1.0) / std::f32::consts::SQRT_2;
        let on_circle = CARD.left_top() + vec2(depth, depth);
        assert!(inside(CARD, radius, on_circle + vec2(0.01, 0.01)));
        assert!(!inside(CARD, radius, on_circle - vec2(0.05, 0.05)));
        // And it reaches further along the edge than the circle does.
        assert!(reach(radius) > radius);
    }

    #[test]
    fn a_short_rectangle_becomes_a_squircle_pill() {
        let pill = Rect::from_min_size(pos2(0.0, 0.0), vec2(120.0, 24.0));
        let points = outline(pill, 100.0);
        let top = points.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let bottom = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        assert!((top - 0.0).abs() < 1e-3 && (bottom - 24.0).abs() < 1e-3);
        assert!(
            points
                .iter()
                .any(|p| (p.x - 0.0).abs() < 1e-3 && (p.y - 12.0).abs() < 1e-3)
        );
    }
}
