//! The song's Spotify Canvas on the full-screen cover and the Canvas stage
//! of the Now Playing panel and full screen. The same switch that lets
//! Kawarp use the loop behind the words turns it on, and a track without one
//! keeps its still cover.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use egui::{Color32, CornerRadius, Rect, TextureHandle, pos2};

use super::motion::Bezier;
use crate::app::App;

/// How long the loop takes to replace the still cover or the loop before it,
/// and its curve: Spicy's `--CanvasFade` and `--CanvasEaseOut`.
const FADE_S: f64 = 0.9;
const FADE_EASE: Bezier = Bezier(0.23, 1.0, 0.32, 1.0);
/// How often to repaint while the loop fades in, and while it plays with
/// Limit Frame Rate on, which holds this to its own rate. Otherwise each new
/// frame wakes the window itself.
const FRAME_MS: u64 = 10;

/// Where the track's Canvas lookup stands.
#[derive(Default)]
enum Lookup {
    /// Nothing asked for this track yet.
    #[default]
    Idle,
    /// The Canvas service is being asked.
    UrlPending,
    /// The MP4 is being downloaded and its player started.
    StreamPending,
    /// No Canvas, or it could not be read: the still cover stays.
    None,
}

enum Reply {
    Url(Option<String>),
    Stream(Option<crate::canvas::Stream>),
}

#[derive(Default)]
struct State {
    /// The track the answers belong to.
    track: Option<String>,
    lookup: Lookup,
    pending: Option<Receiver<Reply>>,
    stream: Option<crate::canvas::Stream>,
    texture: Option<TextureHandle>,
    /// The last loop, held under the next one until it has faded in.
    held: Option<TextureHandle>,
    /// When the current loop was first shown, for its fade in.
    since: Option<f64>,
}

type Shared = Arc<Mutex<State>>;

fn shared(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(egui::Id::unique("lyrics-canvas-cover"), || {
            Arc::new(Mutex::new(State::default()))
        })
        .clone()
    })
}

/// Drops the loop as its window goes away. Its decoder wakes the window, so it
/// holds the window's context, which holds the loop: neither would go alone,
/// and the decoder's thread would outlive every window closed to the tray.
pub(super) fn release(ctx: &egui::Context) {
    let id = egui::Id::unique("lyrics-canvas-cover");
    let state = ctx.data_mut(|data| data.remove_temp::<Shared>(id));
    drop(state);
}

/// Paints the track's Canvas over an already painted still cover, cropped to
/// the cover's square. Falls back silently: the caller's cover stays when
/// there is no loop.
pub fn paint(app: &App, ui: &egui::Ui, rect: Rect, radius: f32) {
    paint_with(app, ui, rect, radius, 1.0);
}

/// The part of a frame a rect shows: cover, not contain, with the overflow a
/// little above centre.
fn cover_uv(source_aspect: f32, target_aspect: f32) -> Rect {
    if source_aspect > target_aspect {
        let visible = target_aspect / source_aspect;
        let inset = (1.0 - visible) / 2.0;
        Rect::from_min_max(pos2(inset, 0.0), pos2(1.0 - inset, 1.0))
    } else {
        let visible = source_aspect / target_aspect;
        let inset = (1.0 - visible) * 0.4;
        Rect::from_min_max(pos2(0.0, inset), pos2(1.0, 1.0 - inset))
    }
}

/// Whether the current track has a Canvas frame to show, or is holding the
/// last one while the next loads, so a view can lay out its tall stage.
pub fn ready(app: &App, ctx: &egui::Context) -> bool {
    let wanted =
        app.settings.lyrics_canvas && !app.settings.lyrics_low_performance && !app.motion.reduced();
    if !wanted {
        return false;
    }
    let state = shared(ctx);
    let state = state.lock().expect("canvas cover");
    // The frame cache when it has the track, a clone otherwise: either way
    // only the uri is read.
    let fallback;
    let uri = match app.frame_now() {
        Some(now) => now.uri.as_str(),
        None => {
            fallback = app.now_playing();
            match &fallback {
                Some(now) => now.uri.as_str(),
                None => return false,
            }
        }
    };
    state.track.as_deref() == Some(uri) && (state.texture.is_some() || state.held.is_some())
}

fn paint_with(app: &App, ui: &egui::Ui, rect: Rect, radius: f32, target_aspect: f32) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    for (texture, alpha) in frames(app, ui) {
        paint_texture(ui, rect, radius, &texture, alpha, target_aspect);
    }
}

/// The loop filling `rect` edge to edge, cropped like a background image,
/// each point's opacity scaled by `mask` at its place in `rect` (0..1 on both
/// axes) so the picture fades into what is around it. Always moves the loop
/// along, so a view can call it before it knows whether to show it; nothing
/// is returned at zero `opacity`.
pub fn stage_shapes(
    app: &App,
    ui: &egui::Ui,
    rect: Rect,
    opacity: f32,
    mask: impl Fn(f32, f32) -> f32,
) -> Vec<egui::Shape> {
    const STEPS: u32 = 16;
    let frames = frames(app, ui);
    if opacity <= 0.0 || rect.height() <= 0.0 || !ui.is_rect_visible(rect) {
        return Vec::new();
    }
    let mut shapes = Vec::new();
    for (texture, alpha) in frames {
        let [width, height] = texture.resolution();
        let source_aspect = if height == 0 {
            9.0 / 16.0
        } else {
            width as f32 / height as f32
        };
        let uv = cover_uv(source_aspect, rect.width() / rect.height());
        let mut mesh = egui::Mesh::with_texture(texture.id());
        for row in 0..=STEPS {
            for column in 0..=STEPS {
                let at = egui::vec2(column as f32, row as f32) / STEPS as f32;
                let shown = mask(at.x, at.y).clamp(0.0, 1.0) * alpha * opacity;
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: rect.lerp_inside(at),
                    uv: uv.lerp_inside(at),
                    color: Color32::from_white_alpha((shown * 255.0).round() as u8),
                });
            }
        }
        let line = STEPS + 1;
        for row in 0..STEPS {
            for column in 0..STEPS {
                let at = row * line + column;
                mesh.add_triangle(at, at + 1, at + line);
                mesh.add_triangle(at + 1, at + line + 1, at + line);
            }
        }
        shapes.push(egui::Shape::mesh(mesh));
    }
    shapes
}

/// Eases 0 to 1 as `x` goes from `from` to `to`.
pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A loop's opacity `age` seconds after its first frame.
fn fade_in(age: f64) -> f32 {
    FADE_EASE.ease((age / FADE_S).clamp(0.0, 1.0) as f32)
}

/// The loop's frames for the lyrics background below full Canvas Blur, as
/// [`frames`] gives them: the same player the cover uses, so the loop is
/// decoded once however many places show it.
pub(super) fn backdrop_frames(app: &App, ui: &egui::Ui) -> Vec<(TextureHandle, f32)> {
    frames(app, ui)
}

/// Moves the lookup and the loop along, and returns what to paint this
/// frame: the held loop under the current one, each with its opacity.
fn frames(app: &App, ui: &egui::Ui) -> Vec<(TextureHandle, f32)> {
    let mut shown = Vec::new();
    let ctx = ui.ctx().clone();
    let shared = shared(&ctx);
    let mut state = shared.lock().expect("canvas cover");
    let now = ui.input(|input| input.time);
    // The frame cache when it has the track, a clone otherwise; the body
    // only reads it, so the borrow can span the whole function.
    let fallback;
    let now_playing: &crate::app::NowPlaying = match app.frame_now() {
        Some(now) => now,
        None => {
            fallback = app.now_playing();
            let Some(now) = &fallback else {
                return shown;
            };
            now
        }
    };
    let wanted =
        app.settings.lyrics_canvas && !app.settings.lyrics_low_performance && !app.motion.reduced();
    if state.track.as_deref() != Some(now_playing.uri.as_str()) {
        // Hold the last canvas while the next track's answer comes in, as
        // the references do, instead of flashing back to the still cover.
        state.track = Some(now_playing.uri.clone());
        state.lookup = Lookup::Idle;
        state.pending = None;
        state.stream = None;
        state.since = None;
        if let Some(texture) = state.texture.take() {
            state.held = Some(texture);
        }
    }
    if !wanted {
        let track = state.track.clone();
        *state = State {
            track,
            ..Default::default()
        };
        return shown;
    }
    if matches!(state.lookup, Lookup::Idle) {
        match now_playing
            .id
            .as_deref()
            .filter(|id| crate::canvas::is_track_id(id))
        {
            Some(id) => {
                let (tx, rx) = std::sync::mpsc::channel();
                state.pending = Some(rx);
                state.lookup = Lookup::UrlPending;
                let ctx = ctx.clone();
                app.backend.art().canvas_url(id.to_owned(), move |url| {
                    let _ = tx.send(Reply::Url(url));
                    ctx.request_repaint();
                });
            }
            None => {
                state.lookup = Lookup::None;
                state.texture = None;
                state.held = None;
                state.since = None;
                state.stream = None;
            }
        }
    }
    let reply = state.pending.as_ref().and_then(|rx| rx.try_recv().ok());
    if let Some(reply) = reply {
        match reply {
            Reply::Url(Some(url)) => {
                let (tx, rx) = std::sync::mpsc::channel();
                state.pending = Some(rx);
                state.lookup = Lookup::StreamPending;
                let ctx = ctx.clone();
                let frames = ctx.clone();
                app.backend.art().canvas_stream(
                    url,
                    // A moment from now, not at once: egui draws twice for a
                    // repaint asked for at once.
                    move || {
                        frames.request_repaint_after_for(
                            std::time::Duration::from_millis(1),
                            egui::ViewportId::ROOT,
                        );
                    },
                    move |stream| {
                        let _ = tx.send(Reply::Stream(stream));
                        ctx.request_repaint();
                    },
                );
            }
            Reply::Url(None) => {
                state.pending = None;
                state.lookup = Lookup::None;
                state.texture = None;
                state.held = None;
                state.since = None;
                state.stream = None;
            }
            Reply::Stream(Some(stream)) => {
                state.pending = None;
                state.lookup = Lookup::None;
                state.stream = Some(stream);
            }
            Reply::Stream(None) => {
                state.pending = None;
                state.lookup = Lookup::None;
                state.texture = None;
                state.held = None;
                state.since = None;
                state.stream = None;
            }
        }
    }
    let runs = super::frame::loop_runs(&app.settings, now_playing.playing);
    let cap = super::frame::cap(&app.settings);
    let mut newest = None;
    if let Some(stream) = &state.stream {
        stream.set_playing(runs);
        stream.set_wakes(wakes(cap, state.texture.is_some()));
        stream.touch();
        while let Some(frame) = stream.next_frame() {
            newest = Some(frame);
        }
    }
    if let Some(frame) = newest {
        if let Some(texture) = state.texture.as_mut() {
            texture.set(frame, egui::TextureOptions::LINEAR);
        } else {
            state.texture =
                Some(ctx.load_texture("lyrics-canvas-cover", frame, egui::TextureOptions::LINEAR));
        }
        if state.since.is_none() {
            state.since = Some(now);
        }
    }
    if let Some(held) = state.held.clone() {
        shown.push((held, 1.0));
    }
    let Some(texture) = state.texture.clone() else {
        return shown;
    };
    let since = *state.since.get_or_insert(now);
    let alpha = fade_in(now - since);
    shown.push((texture, alpha));
    if alpha >= 1.0 {
        state.held = None;
    }
    if alpha < 1.0 || (runs && cap.is_some()) {
        super::frame::request(&ctx, cap, std::time::Duration::from_millis(FRAME_MS));
    }
    shown
}

/// Whether each new frame wakes the window itself. With Limit Frame Rate on
/// the loop asks for its frames on that beat once it shows, so only the first
/// has to: until then nothing may be asking, as over a still background.
fn wakes(cap: Option<u32>, showing: bool) -> bool {
    cap.is_none() || !showing
}

fn paint_texture(
    ui: &egui::Ui,
    rect: Rect,
    radius: f32,
    texture: &TextureHandle,
    alpha: f32,
    target_aspect: f32,
) {
    let tint = if alpha >= 1.0 {
        Color32::WHITE
    } else {
        Color32::from_white_alpha((alpha * 255.0).round() as u8)
    };
    let [width, height] = texture.resolution();
    let source_aspect = if height == 0 {
        9.0 / 16.0
    } else {
        width as f32 / height as f32
    };
    egui::Image::new(texture)
        .uv(cover_uv(source_aspect, target_aspect))
        .corner_radius(CornerRadius::same(radius.min(127.0) as u8))
        .tint(tint)
        .paint_at(ui, rect);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_rect(uv: Rect, min: (f32, f32), max: (f32, f32)) {
        assert!((uv.min.x - min.0).abs() < 1e-5, "{uv:?}");
        assert!((uv.min.y - min.1).abs() < 1e-5, "{uv:?}");
        assert!((uv.max.x - max.0).abs() < 1e-5, "{uv:?}");
        assert!((uv.max.y - max.1).abs() < 1e-5, "{uv:?}");
    }

    /// The loop goes with its window, though its decoder holds the context.
    #[test]
    fn closing_the_window_drops_the_loop() {
        let ctx = egui::Context::default();
        let (tx, rx) = std::sync::mpsc::channel();
        shared(&ctx).lock().unwrap().pending = Some(rx);
        assert!(tx.send(Reply::Url(None)).is_ok());
        release(&ctx);
        assert!(tx.send(Reply::Url(None)).is_err(), "nothing holds it now");
    }

    /// Under Limit Frame Rate nothing asks for frames before there is a loop
    /// to show, so the first one wakes the window.
    #[test]
    fn a_loops_first_frame_wakes_the_window_under_a_frame_rate_limit() {
        assert!(wakes(Some(30), false));
        assert!(!wakes(Some(30), true), "the limit's own beat asks then");
        assert!(wakes(None, false) && wakes(None, true));
    }

    /// Spicy's 900 ms ease-out: most of the way in early, whole at the end.
    #[test]
    fn a_loop_fades_in_over_spicys_900_ms() {
        assert_eq!(fade_in(0.0), 0.0);
        assert!(fade_in(0.3) > 0.7, "{}", fade_in(0.3));
        assert!(fade_in(0.6) < 1.0, "{}", fade_in(0.6));
        assert_eq!(fade_in(0.9), 1.0);
        assert_eq!(fade_in(5.0), 1.0);
    }

    #[test]
    fn a_wide_canvas_is_cropped_at_its_sides_on_a_square_cover() {
        assert_rect(cover_uv(16.0 / 9.0, 1.0), (0.21875, 0.0), (0.78125, 1.0));
    }

    #[test]
    fn a_portrait_canvas_is_cropped_at_its_top_and_bottom() {
        assert_rect(cover_uv(9.0 / 16.0, 1.0), (0.0, 0.175), (1.0, 0.825));
        assert_rect(cover_uv(0.5625, 0.5625), (0.0, 0.0), (1.0, 1.0));
    }

    #[test]
    fn a_portrait_column_crops_a_portrait_canvas_at_its_sides() {
        assert_rect(cover_uv(0.5625, 0.45), (0.1, 0.0), (0.9, 1.0));
    }

    #[test]
    fn the_same_aspect_fills_the_whole_texture() {
        assert_rect(cover_uv(1.0, 1.0), (0.0, 0.0), (1.0, 1.0));
        assert_rect(cover_uv(0.45, 0.45), (0.0, 0.0), (1.0, 1.0));
    }
}
