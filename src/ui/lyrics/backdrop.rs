//! Spicy Lyrics' dynamic background: the cover blurred small, warped by
//! moving noise and stretched over the page (a port of @kawarp/core as
//! Spicy Lyrics Mobile runs it). A track with a Canvas fades Kawarp out for
//! the canvas's own blurred, graded ambient, as Mobile's CanvasBackdrop and
//! the desktop extension's Canvas Ambient do, and Kawarp comes back when the
//! track has none. The blur runs off the UI thread once per cover; each frame
//! is one shader pass on the graphics card, or one stretched texture for the
//! canvas ambient.

use std::sync::{Arc, Mutex};

use egui::{Color32, Rect};

use crate::app::App;

/// Spicy's options: 8 Kawase passes, a 500 ms first crossfade that becomes
/// 1000 ms after the first second, a tenth of the speed when paused.
const BLUR_PASSES: usize = 8;
const FIRST_CROSSFADE_S: f64 = 0.5;
const CROSSFADE_S: f64 = 1.0;
const PAUSED_RATE: f32 = 0.1;
/// Flow at the quietest and loudest music, before the song's energy joins it.
/// Spicy runs Kawarp at 1 while playing; the energy adds a gentle lift.
const BASE_RATE: f32 = 0.85;
const ENERGY_RATE: f32 = 0.45;
/// How quickly the Canvas ambient eases towards each new frame.
const VIDEO_SMOOTHING_S: f32 = 0.1;
/// Energy without an audio analysis, as Spicy's own neutral value.
const NEUTRAL_ENERGY: f32 = 0.35;
/// Easing times for play/pause and for the music's energy, in seconds.
const PLAY_EASE_S: f32 = 0.6;
const ENERGY_ATTACK_S: f32 = 1.1;
const ENERGY_RELEASE_S: f32 = 2.8;
/// Samples read from the visualizer's post-EQ, pre-volume tap for the energy.
const ENERGY_SAMPLES: usize = 2_048;

/// Maps an RMS level to 0..1 over a 34 dB window, quiet at -40 dB and loud at
/// -6 dB, so the background breathes with the music instead of following an
/// absolute level that every modern master pins near the top.
fn energy_from_rms(rms: f32) -> f32 {
    let db = 20.0 * rms.max(1e-5).log10();
    ((db + 40.0) / 34.0).clamp(0.0, 1.0)
}

fn ease(dt: f32, seconds: f32) -> f32 {
    1.0 - (-dt / seconds.max(0.001)).exp()
}

fn audio_energy(app: &App, now: Option<&crate::app::NowPlaying>) -> Option<f32> {
    if !app.visualizer_sounding(now) {
        return None;
    }
    let samples = app.winamp.tap.window(ENERGY_SAMPLES, app.visualizer_lag());
    if samples.is_empty() {
        return None;
    }
    let rms =
        (samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32).sqrt();
    Some(energy_from_rms(rms))
}

fn blur(image: &image::RgbaImage) -> egui::ColorImage {
    crate::canvas::blur_frame(image, BLUR_PASSES)
}

#[derive(Default)]
pub struct Backdrop {
    uri: Option<String>,
    pending: Option<std::sync::mpsc::Receiver<Option<egui::ColorImage>>>,
    current: Option<egui::TextureHandle>,
    next: Option<egui::TextureHandle>,
    black: Option<egui::TextureHandle>,
    since: Option<f64>,
    created: Option<f64>,
    transition_s: f64,
    time: f32,
    speed: f32,
    play: f32,
    energy: f32,
    last: Option<f64>,
    /// The track whose Canvas was last looked up or is playing.
    canvas_track: Option<String>,
    canvas_pending: Option<std::sync::mpsc::Receiver<Option<crate::canvas::BlurredVideo>>>,
    video: Option<VideoFrames>,
    /// How far the Canvas ambient has replaced Kawarp (0..1).
    ambient: f32,
}

/// A decoded Canvas loop on the graphics card. The texture is updated in
/// place as the loop advances, so only one frame is ever held by egui.
struct VideoFrames {
    frames: Vec<egui::ColorImage>,
    fps: f32,
    texture: Option<egui::TextureHandle>,
    clock: f64,
    index: usize,
    /// The colours on screen, eased towards the loop's current frame so a
    /// new frame flows in instead of swapping the whole picture at once.
    shown: Vec<[f32; 4]>,
}

type Shared = Arc<Mutex<Backdrop>>;

fn shared(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(egui::Id::new("lyrics-kawarp"), || {
            Arc::new(Mutex::new(Backdrop::default()))
        })
        .clone()
    })
}

impl Backdrop {
    fn want(
        &mut self,
        ctx: &egui::Context,
        app: &App,
        art: Option<&str>,
        track: Option<&str>,
        track_id: Option<&str>,
    ) {
        if self.uri.as_deref() != art {
            self.uri = art.map(str::to_owned);
            if let Some(uri) = art {
                let (tx, rx) = std::sync::mpsc::channel();
                self.pending = Some(rx);
                let art_loader = app.backend.art();
                let ctx = ctx.clone();
                art_loader.kawarp(uri.to_owned(), blur, move |image| {
                    let _ = tx.send(image);
                    ctx.request_repaint();
                });
            }
        }
        if self.canvas_track.as_deref() != track {
            self.canvas_track = track.map(str::to_owned);
            // Keep the last loop while the next track's answer comes in, so
            // the ambient does not flash back to Kawarp between songs.
            self.canvas_pending = None;
            let Some(track_id) = track_id.filter(|id| crate::canvas::is_track_id(id)) else {
                self.clear_video();
                return;
            };
            if !app.settings.lyrics_canvas {
                self.clear_video();
                return;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            self.canvas_pending = Some(rx);
            let art = app.backend.art().clone();
            let ctx = ctx.clone();
            let video_art = art.clone();
            art.canvas_url(track_id.to_owned(), move |url| {
                let Some(url) = url else {
                    let _ = tx.send(None);
                    ctx.request_repaint();
                    return;
                };
                let tx = tx.clone();
                let ctx = ctx.clone();
                video_art.canvas_video(url, move |video| {
                    let _ = tx.send(video);
                    ctx.request_repaint();
                });
            });
        }
    }

    fn receive(&mut self, ctx: &egui::Context, now: f64) {
        if let Some(rx) = &self.canvas_pending {
            match rx.try_recv() {
                Ok(video) => {
                    self.canvas_pending = None;
                    match video {
                        Some(video) => self.start_video(ctx, video),
                        None => self.clear_video(),
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.canvas_pending = None;
                    self.clear_video();
                }
            }
        }
        let Some(rx) = &self.pending else { return };
        let Ok(image) = rx.try_recv() else { return };
        self.pending = None;
        let Some(image) = image else { return };
        let texture = ctx.load_texture("lyrics-kawarp", image, egui::TextureOptions::LINEAR);
        match self.next.take() {
            None => {
                self.current = Some(texture.clone());
                self.next = Some(texture);
                self.since = None;
            }
            Some(previous) => {
                self.current = Some(previous);
                self.next = Some(texture);
                self.since = Some(now);
            }
        }
    }

    /// Drops the loop's frames but keeps its last texture, so the ambient
    /// fades out over the last frame instead of cutting.
    fn clear_video(&mut self) {
        if let Some(video) = &mut self.video {
            video.frames.clear();
        }
    }

    fn start_video(&mut self, ctx: &egui::Context, video: crate::canvas::BlurredVideo) {
        let frames = video.frames;
        if frames.is_empty() {
            return;
        }
        log::debug!(
            "backdrop: canvas video started with {} frames at {:.1} fps",
            frames.len(),
            video.fps
        );
        let texture = ctx.load_texture(
            "lyrics-canvas",
            frames[0].clone(),
            egui::TextureOptions::LINEAR,
        );
        self.video = Some(VideoFrames {
            frames,
            fps: video.fps.max(1.0),
            texture: Some(texture),
            clock: 0.0,
            index: 0,
            shown: Vec::new(),
        });
    }

    fn blend(&mut self, now: f64) -> f32 {
        let Some(since) = self.since else { return 1.0 };
        let f = ((now - since) / self.transition_s.max(0.001)).min(1.0);
        if f >= 1.0 {
            self.since = None;
            self.current = self.next.clone();
        }
        (0.5 - 0.5 * (f * std::f64::consts::PI).cos()) as f32
    }
}

/// Cover Ambience: the cover's own blurred colours as a soft glow around
/// `cover`, under it, fading out over `reach` points. Uses the picture the
/// backdrop already blurred, so it costs one textured mesh.
pub fn glow(ui: &egui::Ui, cover: Rect, reach: f32, strength: f32) {
    let shared = shared(ui.ctx());
    let backdrop = shared.lock().expect("backdrop");
    let Some(texture) = backdrop.next.as_ref().or(backdrop.current.as_ref()) else {
        return;
    };
    let id = texture.id();
    drop(backdrop);
    if reach <= 0.0 {
        return;
    }
    // One mesh over the cover and its surround, its opacity easing from
    // `strength` at the cover's edge to nothing `reach` points out.
    const STEPS: u32 = 24;
    let outer = cover.expand(reach);
    let mut mesh = egui::Mesh::with_texture(id);
    for row in 0..=STEPS {
        for column in 0..=STEPS {
            let at = egui::vec2(column as f32, row as f32) / STEPS as f32;
            let pos = outer.lerp_inside(at);
            let dx = (cover.left() - pos.x).max(pos.x - cover.right()).max(0.0);
            let dy = (cover.top() - pos.y).max(pos.y - cover.bottom()).max(0.0);
            let out = (dx * dx + dy * dy).sqrt() / reach;
            let t = (1.0 - out).clamp(0.0, 1.0);
            let alpha = strength * t * t * (3.0 - 2.0 * t);
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: egui::pos2(at.x, at.y),
                color: Color32::from_white_alpha((alpha * 255.0) as u8),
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
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// Paints the background over `rect`; `filter` is the CSS `saturate()` and
/// `brightness()` over it (2.5 and 0.65 on the page, 2.65 and 0.6 in the
/// side panel). Returns whether it could draw.
pub fn paint(app: &App, ui: &egui::Ui, rect: Rect, filter: (f32, f32)) -> bool {
    let ctx = ui.ctx().clone();
    let shared = shared(&ctx);
    let mut backdrop = shared.lock().expect("backdrop");
    let now = ui.input(|i| i.time);
    let created = *backdrop.created.get_or_insert(now);
    backdrop.transition_s = if now - created < FIRST_CROSSFADE_S * 2.0 {
        FIRST_CROSSFADE_S
    } else {
        CROSSFADE_S
    };
    let now_playing = app.now_playing();
    let playing = now_playing.as_ref().is_some_and(|n| n.playing);
    let uri = now_playing
        .as_ref()
        .and_then(|n| n.art_small.clone().or_else(|| n.art_url.clone()));
    let track = now_playing.as_ref().map(|now| now.uri.as_str());
    let track_id = now_playing.as_ref().and_then(|now| now.id.as_deref());
    backdrop.want(&ctx, app, uri.as_deref(), track, track_id);
    backdrop.receive(&ctx, now);
    if !app.settings.lyrics_canvas {
        backdrop.clear_video();
        backdrop.canvas_pending = None;
        backdrop.canvas_track = None;
    }
    let black = backdrop
        .black
        .get_or_insert_with(|| {
            ctx.load_texture(
                "lyrics-kawarp-black",
                egui::ColorImage::filled([1, 1], Color32::BLACK),
                egui::TextureOptions::LINEAR,
            )
        })
        .id();
    let low = app.settings.lyrics_low_performance;
    let reduced = app.motion.reduced();
    let dt = backdrop
        .last
        .map_or(0.0, |last| (now - last).clamp(0.0, 0.1) as f32);
    backdrop.last = Some(now);
    let target_energy = audio_energy(app, now_playing.as_ref()).unwrap_or(NEUTRAL_ENERGY);
    let target_play = if playing { 1.0 } else { 0.0 };
    backdrop.play += (target_play - backdrop.play) * ease(dt, PLAY_EASE_S);
    let energy_tau = if target_energy > backdrop.energy {
        ENERGY_ATTACK_S
    } else {
        ENERGY_RELEASE_S
    };
    backdrop.energy += (target_energy - backdrop.energy) * ease(dt, energy_tau);
    let target = if reduced || low {
        0.0
    } else if playing {
        BASE_RATE + ENERGY_RATE * backdrop.energy
    } else {
        PAUSED_RATE
    };
    if backdrop.speed == 0.0 {
        backdrop.speed = target;
    }
    backdrop.speed += (target - backdrop.speed) * ease(dt, PLAY_EASE_S);
    if !low && !reduced {
        backdrop.time += dt * backdrop.speed;
    }
    let scale = if reduced || low {
        1.0
    } else {
        1.0 + 0.03 * backdrop.energy * backdrop.play
    };
    let video_frame = backdrop.video.as_mut().and_then(|video| {
        if low || reduced || video.frames.is_empty() {
            return None;
        }
        if playing {
            video.clock += f64::from(dt);
            video.index = ((video.clock * f64::from(video.fps)) as usize) % video.frames.len();
            // Kawarp's video smoothing: ease towards the current frame with
            // a 100 ms response, as Spicy runs it, so the warped picture
            // drifts between frames rather than stepping at the loop's rate.
            let target = &video.frames[video.index];
            let response = ease(dt, VIDEO_SMOOTHING_S);
            if video.shown.len() == target.pixels.len() {
                for (shown, pixel) in video.shown.iter_mut().zip(&target.pixels) {
                    let goal = pixel.to_array();
                    for (channel, value) in shown.iter_mut().zip(goal) {
                        *channel += (f32::from(value) - *channel) * response;
                    }
                }
            } else {
                video.shown = target
                    .pixels
                    .iter()
                    .map(|pixel| pixel.to_array().map(f32::from))
                    .collect();
            }
            let image = egui::ColorImage::new(
                target.size,
                video
                    .shown
                    .iter()
                    .map(|[r, g, b, a]| {
                        Color32::from_rgba_premultiplied(*r as u8, *g as u8, *b as u8, *a as u8)
                    })
                    .collect(),
            );
            if let Some(texture) = &mut video.texture {
                texture.set(image, egui::TextureOptions::LINEAR);
            }
        }
        video.texture.as_ref().map(egui::TextureHandle::id)
    });
    let video_texture = backdrop
        .video
        .as_ref()
        .and_then(|video| video.texture.as_ref().map(egui::TextureHandle::id));
    // A Canvas becomes Kawarp's picture, as better-lyrics' Kawarp warps
    // whatever source it is given: the loop's current frame flows through
    // the same domain warp as a cover would, at the display's rate, instead
    // of being stretched flat at the loop's own few frames a second. Kawarp
    // crossfades between the cover and the loop as the loop comes and goes.
    let target = if video_frame.is_some() { 1.0 } else { 0.0 };
    backdrop.ambient += (target - backdrop.ambient) * ease(dt, 0.45);
    if (target - backdrop.ambient).abs() < 0.001 {
        backdrop.ambient = target;
    }
    let mixing = (target - backdrop.ambient).abs() > 0.001;
    let cover_blend = backdrop.blend(now);
    let cover = backdrop
        .current
        .as_ref()
        .map_or(black, egui::TextureHandle::id);
    let cover_next = backdrop
        .next
        .as_ref()
        .map_or(black, egui::TextureHandle::id);
    let (current, next, blend) = match video_texture {
        // Settled on the loop: warp it alone.
        Some(frame) if backdrop.ambient >= 1.0 => (frame, frame, 1.0),
        // Coming or going: from the cover to the loop.
        Some(frame) if backdrop.ambient > 0.0 => (cover_next, frame, backdrop.ambient),
        _ => (cover, cover_next, cover_blend),
    };
    super::gpu::background(
        &ui.painter().with_clip_rect(rect),
        rect,
        current,
        next,
        backdrop.time,
        blend,
        scale,
        filter,
    );
    let crossfading = backdrop.since.is_some();
    drop(backdrop);
    if crossfading || mixing || (!low && playing && !reduced) {
        ctx.request_repaint_after(std::time::Duration::from_millis(8));
    } else if !low && !reduced {
        // Paused, a tenth of the speed: 20 frames a second look the same.
        crate::theme::repaint_after(&ctx, std::time::Duration::from_millis(50));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_breathes_with_the_music() {
        assert_eq!(energy_from_rms(0.0), 0.0);
        assert!(energy_from_rms(0.02) < energy_from_rms(0.2));
        assert!((energy_from_rms(0.5) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn playing_eases_faster_than_the_energy_alone() {
        // A frame at 60 Hz moves play most of the way in about half a second,
        // while the energy attack is deliberately slower.
        assert!(ease(1.0 / 60.0, PLAY_EASE_S) > ease(1.0 / 60.0, ENERGY_ATTACK_S));
        assert!(ease(0.6, PLAY_EASE_S) > 0.6);
    }
}
