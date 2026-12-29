//! Spicy Lyrics' frosted glass for the lyrics views' pills and round
//! buttons. The scene behind is blurred and filtered on the graphics card,
//! as CSS `backdrop-filter` does; a solid glass stands in for low
//! performance mode and wherever the card cannot draw it.

use egui::epaint::Shadow;
use egui::{Color32, Rect, Shape, Stroke, StrokeKind};

use super::gpu::{self, Frost};

/// One glass: the frost, its cast shadow (CSS `box-shadow` offset, blur and
/// a negative spread, in points) and how strong its ring is when solid.
#[derive(Clone, Copy, Debug)]
pub struct Glass {
    pub frost: Frost,
    shadow_y: i8,
    shadow_blur: u8,
    shadow_inset: f32,
    shadow_alpha: u8,
}

/// Spicy's grouped capsule (the view pill and the Lyrics / Up Next switch):
/// `rgba(255,255,255,0.08)` over `blur(24px) contrast(0.6) brightness(0.8)
/// saturate(1.8)`, a .22 top highlight and a .1 ring, cast
/// `0 12px 28px -12px rgba(8,10,18,0.45)`.
pub const CAPSULE: Glass = Glass {
    frost: Frost {
        blur: 24.0,
        contrast: 0.6,
        brightness: 0.8,
        saturate: 1.8,
        saturate_first: false,
        tint: [0.08, 0.08, 0.08, 0.08],
        edges: [0.22, 0.10, 0.0],
    },
    shadow_y: 12,
    shadow_blur: 28,
    shadow_inset: 12.0,
    shadow_alpha: 115,
};

/// Spicy's round view button: `rgba(0,0,0,0.10)` over `blur(12px)
/// saturate(1.6) brightness(1.05)`, insets .36 top, .16 ring and .18
/// bottom, cast `0 10px 24px -8px rgba(8,10,18,0.42)`.
pub const ROUND: Glass = Glass {
    frost: Frost {
        blur: 12.0,
        contrast: 1.0,
        brightness: 1.05,
        saturate: 1.6,
        saturate_first: true,
        tint: [0.0, 0.0, 0.0, 0.10],
        edges: [0.36, 0.16, 0.18],
    },
    shadow_y: 10,
    shadow_blur: 24,
    shadow_inset: 8.0,
    shadow_alpha: 107,
};

/// [`ROUND`] under the pointer: its fill turns `rgba(255,255,255,0.12)`.
pub const ROUND_HOVER: Glass = Glass {
    frost: Frost {
        tint: [0.12, 0.12, 0.12, 0.12],
        ..ROUND.frost
    },
    ..ROUND
};

/// The solid glass's fill, Spicy's `rgba(30,30,34,0.92)`.
pub(super) const SOLID: Color32 = Color32::from_rgba_premultiplied(28, 28, 31, 235);

/// Paints `glass` over `rect` with corners of `radius`, faded with the
/// painter. `solid` asks for the solid stand-in, as low performance mode
/// does; it is also used until the graphics card can draw the frost.
pub fn paint(painter: &egui::Painter, rect: Rect, radius: f32, glass: &Glass, solid: bool) {
    let shadow = Shadow {
        offset: [0, glass.shadow_y],
        blur: glass.shadow_blur,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(8, 10, 18, glass.shadow_alpha),
    }
    .as_shape(
        rect.shrink(glass.shadow_inset),
        radius.min(rect.height() / 2.0),
    );
    if solid || !gpu::frost_ready(painter.ctx()) {
        painter.add(shadow);
        painter.rect(
            rect,
            radius,
            SOLID,
            Stroke::new(1.0, white(glass.frost.edges[1])),
            StrokeKind::Inside,
        );
        return;
    }
    gpu::frost(painter, rect, radius, glass.frost, [Shape::Rect(shadow)]);
}

/// A held menu's frost: the scene behind `rect` blurred under `tint`
/// (premultiplied), without `under` showing through. Haze's ultra-thin
/// material over the page, and the plate's own over that. Answers whether the
/// graphics card can blur it; asking builds the shaders, so only the first
/// frame has to do without.
pub(crate) fn held_frost(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    tint: Color32,
    under: impl IntoIterator<Item = Shape>,
) -> bool {
    let ready = gpu::frost_ready(painter.ctx());
    let look = Frost {
        blur: 24.0,
        contrast: 1.0,
        brightness: 1.0,
        saturate: 1.0,
        saturate_first: true,
        tint: tint.to_array().map(|channel| f32::from(channel) / 255.0),
        edges: [0.0; 3],
    };
    gpu::frost(painter, rect, radius, look, under);
    ready
}

fn white(alpha: f32) -> Color32 {
    Color32::from_white_alpha((alpha * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recipes_are_spicys() {
        assert_eq!(
            (
                CAPSULE.frost.contrast,
                CAPSULE.frost.brightness,
                CAPSULE.frost.saturate
            ),
            (0.6, 0.8, 1.8)
        );
        assert_eq!(CAPSULE.frost.blur, 24.0);
        // CSS order: Spicy brightens the capsule first and saturates the
        // round buttons first.
        const {
            assert!(!CAPSULE.frost.saturate_first);
            assert!(ROUND.frost.saturate_first && ROUND_HOVER.frost.saturate_first);
        }
        assert_eq!(ROUND.frost.blur, 12.0);
        assert_eq!(ROUND_HOVER.frost.blur, ROUND.frost.blur);
        assert_eq!(ROUND_HOVER.frost.tint[3], 0.12);
        // Premultiplied: a white tint's colour equals its alpha, black's is 0.
        assert!(
            CAPSULE.frost.tint[..3]
                .iter()
                .all(|c| *c == CAPSULE.frost.tint[3])
        );
        assert!(ROUND.frost.tint[..3].iter().all(|c| *c == 0.0));
    }

    #[test]
    fn without_a_graphics_card_the_glass_is_solid() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(egui::pos2(10.0, 10.0), egui::vec2(120.0, 44.0));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint(ui.painter(), rect, 22.0, &CAPSULE, false);
        });
        output.textures_delta.clear();
        let shapes: Vec<Shape> = output.shapes.into_iter().map(|c| c.shape).collect();
        assert!(
            !shapes
                .iter()
                .any(|shape| matches!(shape, Shape::Callback(_))),
            "no renderer was built, so nothing may wait on one"
        );
        assert!(shapes.iter().any(|shape| matches!(
            shape,
            Shape::Rect(rect) if rect.fill == SOLID
        )));
    }
}
