//! A frame-time readout for lyrics performance work. Compiled into debug
//! builds and demo builds (behind `--demo-hud`); never a user-facing setting.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use egui::{Color32, FontId, Rect, vec2};

static FORCED: AtomicBool = AtomicBool::new(false);

/// Shows the readout in a demo build that otherwise would not have it.
#[cfg(feature = "demo")]
pub fn enable() {
    FORCED.store(true, Ordering::Relaxed);
}

fn enabled() -> bool {
    cfg!(debug_assertions) || FORCED.load(Ordering::Relaxed)
}

#[derive(Clone, Default)]
struct Meter {
    /// Averages over the last half second of real frames.
    frame_ms: f32,
    stage_ms: f32,
    last: Option<Instant>,
    window: Option<Instant>,
    frames: u32,
    stage_sum: f64,
}

/// Adds one frame to the readout. `stage` is the lyrics work alone; frames
/// are timed by the clock so a skipped vsync reads as a long frame.
pub fn frame(ctx: &egui::Context, stage: Duration) {
    let now = Instant::now();
    let stage_ms = stage.as_secs_f64() * 1000.0;
    ctx.data_mut(|data| {
        let meter: &mut Meter = data.get_temp_mut_or_default(egui::Id::unique("lyrics-frame-hud"));
        let Some(last) = meter.last.replace(now) else {
            meter.window = Some(now);
            return;
        };
        let gap = now.saturating_duration_since(last);
        // A startup stall or a hidden window is not a frame time.
        if gap > Duration::from_secs(1) {
            meter.window = Some(now);
            meter.frames = 0;
            meter.stage_sum = 0.0;
            return;
        }
        let start = *meter.window.get_or_insert(now);
        meter.frames += 1;
        meter.stage_sum += stage_ms;
        let span = now.saturating_duration_since(start);
        if span >= Duration::from_millis(500) && meter.frames > 0 {
            meter.frame_ms = span.as_secs_f32() * 1000.0 / meter.frames as f32;
            meter.stage_ms = (meter.stage_sum / f64::from(meter.frames)) as f32;
            meter.window = Some(now);
            meter.frames = 0;
            meter.stage_sum = 0.0;
        }
    });
}

/// Draws the readout at the lyrics area's top left.
pub fn paint(ui: &egui::Ui, rect: Rect) {
    if !enabled() {
        return;
    }
    let meter: Meter = ui
        .ctx()
        .data(|data| data.get_temp(egui::Id::unique("lyrics-frame-hud")))
        .unwrap_or_default();
    if meter.frame_ms <= 0.0 {
        return;
    }
    let fps = 1000.0 / meter.frame_ms;
    let color = if meter.frame_ms <= 18.0 {
        Color32::from_rgb(120, 230, 140)
    } else if meter.frame_ms <= 34.0 {
        Color32::from_rgb(240, 210, 110)
    } else {
        Color32::from_rgb(245, 120, 120)
    };
    let text = format!(
        "{fps:.0} fps  {:.1} ms frame  {:.2} ms lyrics",
        meter.frame_ms, meter.stage_ms
    );
    let galley = ui
        .painter()
        .layout_no_wrap(text, FontId::monospace(11.0), color);
    let at = rect.left_top() + vec2(10.0, 10.0);
    ui.painter().rect_filled(
        Rect::from_min_size(at, galley.size() + vec2(12.0, 8.0)),
        4.0,
        Color32::from_black_alpha(170),
    );
    ui.painter().galley(at + vec2(6.0, 4.0), galley, color);
}
