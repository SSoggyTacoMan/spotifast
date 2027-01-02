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

/// Below this, the flow and its play lift have come to rest.
const SETTLED: f32 = 0.005;

/// How fast Kawarp flows: not at all when it is still (low performance or
/// reduced motion) or holding its frame with the paused music, a tenth of
/// the speed when paused otherwise, and with the music's energy as it plays.
fn target_speed(still: bool, playing: bool, hold: bool, energy: f32) -> f32 {
    if still || hold {
        0.0
    } else if playing {
        BASE_RATE + ENERGY_RATE * energy
    } else {
        PAUSED_RATE
    }
}

/// What Kawarp asks of the next frame.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// Something moves: the next display frame, or the cap's beat.
    Frame,
    /// Paused, flowing at a tenth of the speed.
    Drift,
    /// Still, or holding its frame with the music: no frame at all.
    Rest,
}

/// `changing` is a crossfade between pictures, `settling` a held flow still
/// easing to a stop, `video` a Canvas loop being warped.
fn next_frame(
    changing: bool,
    still: bool,
    playing: bool,
    hold: bool,
    settling: bool,
    video: bool,
) -> Next {
    if changing || (!still && (playing || settling || (video && !hold))) {
        Next::Frame
    } else if !still && !hold {
        Next::Drift
    } else {
        Next::Rest
    }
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

/// The Canvas ambient below full Canvas Blur, as Spicy Lyrics Mobile's
/// `CanvasBackdrop`: the buffer's width, its zoom at full blur, and the
/// widest Gaussian one pass of the kernel reaches.
const AMBIENT_WIDTH: f32 = 256.0;
const AMBIENT_OVERSCAN: f32 = 1.3;
const AMBIENT_MAX_SIGMA: f32 = 16.0;

/// How far the glow softens, as a share of the page's width: the Kawase
/// passes' Gaussian (each pass averages texels ±i and ±(i + 1), a variance of
/// ((i + 1)² + i²) / 2) across the glow's 128 texels.
fn glow_sigma() -> f32 {
    let variance: f32 = (0..BLUR_PASSES)
        .map(|i| {
            let i = i as f32;
            ((i + 1.0).powi(2) + i * i) / 2.0
        })
        .sum();
    variance.sqrt() / 128.0
}

/// Canvas Blur (0 to 100) as a share of the glow. At 1 the warped glow
/// shows; below it, the loop itself.
fn canvas_share(blur: u32) -> f32 {
    blur.min(100) as f32 / 100.0
}

/// How the loop is drawn behind the lyrics at `share` of the glow, over
/// `rect`, from a frame `source` pixels big: covering the page from its
/// middle, zoomed, blurred and saturated towards the glow as `share` grows,
/// and at the page's brightness throughout, as Mobile grades it.
fn ambient_plan(
    share: f32,
    rect: Rect,
    source: [usize; 2],
    filter: (f32, f32),
    alpha: f32,
) -> super::gpu::Ambient {
    let share = share.clamp(0.0, 1.0);
    let page = rect.width().max(1.0) / rect.height().max(1.0);
    let frame = if source[1] == 0 {
        9.0 / 16.0
    } else {
        source[0] as f32 / source[1] as f32
    };
    let (mut width, mut height) = if frame > page {
        (page / frame, 1.0)
    } else {
        (1.0, frame / page)
    };
    let zoom = 1.0 + (AMBIENT_OVERSCAN - 1.0) * share;
    width /= zoom;
    height /= zoom;
    let uv = Rect::from_center_size(egui::pos2(0.5, 0.5), egui::vec2(width, height));
    // A light blur keeps the loop's own pixels. The 256-wide glow buffer
    // is only for a heavy blur, where that size is enough.
    let buffer = if share < 0.5 {
        (
            (source[0] as i32).clamp(1, 1920),
            (source[1] as i32).clamp(1, 1920),
        )
    } else {
        (
            AMBIENT_WIDTH as i32,
            ((AMBIENT_WIDTH / page).round() as i32).clamp(1, 1024),
        )
    };
    // The page's Gaussian in buffer texels, split over enough passes that
    // each stays within the kernel's reach: n passes of σ/√n make σ.
    let sigma = glow_sigma() * share * buffer.0 as f32;
    let passes = if sigma < 0.5 {
        0
    } else {
        ((sigma / AMBIENT_MAX_SIGMA).powi(2).ceil() as u32).max(1)
    };
    let per_pass = if passes == 0 {
        0.0
    } else {
        sigma / (passes as f32).sqrt()
    };
    super::gpu::Ambient {
        uv,
        buffer: (passes > 0).then_some(buffer),
        sigma: per_pass,
        passes,
        filter: (1.0 + (filter.0 - 1.0) * share, filter.1),
        alpha,
    }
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

/// Whether the Canvas becomes Kawarp's warped glow: at full Canvas Blur.
/// Below it the loop plays over Kawarp instead, from the cover's player.
fn glow_canvas(app: &App) -> bool {
    app.settings.lyrics_canvas && canvas_share(app.settings.lyrics_canvas_blur) >= 1.0
}

fn shared(ctx: &egui::Context) -> Shared {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(egui::Id::unique("lyrics-kawarp"), || {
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
            if !glow_canvas(app) {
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

    /// Whether there is no picture yet, or none at all: plain black, which
    /// looks the same however it flows.
    fn blank(&self) -> bool {
        self.current.is_none()
            && self.next.is_none()
            && self
                .video
                .as_ref()
                .is_none_or(|video| video.texture.is_none())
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
    // The frame cache when it has the track, a clone otherwise: this runs
    // every frame and only reads the few fields below.
    let fallback;
    let now_playing: Option<&crate::app::NowPlaying> = match app.frame_now() {
        Some(now) => Some(now),
        None => {
            fallback = app.now_playing();
            fallback.as_ref()
        }
    };
    let playing = now_playing.is_some_and(|n| n.playing);
    // Borrowed, not cloned: `want` only reads them.
    let uri = now_playing.and_then(|n| n.art_small.as_deref().or(n.art_url.as_deref()));
    let track = now_playing.map(|now| now.uri.as_str());
    let track_id = now_playing.and_then(|now| now.id.as_deref());
    backdrop.want(&ctx, app, uri, track, track_id);
    backdrop.receive(&ctx, now);
    if !glow_canvas(app) {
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
    let first = backdrop.last.is_none();
    let dt = backdrop
        .last
        .map_or(0.0, |last| (now - last).clamp(0.0, 0.1) as f32);
    backdrop.last = Some(now);
    let target_energy = audio_energy(app, now_playing).unwrap_or(NEUTRAL_ENERGY);
    let target_play = if playing { 1.0 } else { 0.0 };
    backdrop.play += (target_play - backdrop.play) * ease(dt, PLAY_EASE_S);
    let energy_tau = if target_energy > backdrop.energy {
        ENERGY_ATTACK_S
    } else {
        ENERGY_RELEASE_S
    };
    backdrop.energy += (target_energy - backdrop.energy) * ease(dt, energy_tau);
    let still = reduced || low;
    let runs = super::frame::loop_runs(&app.settings, playing);
    let hold = !runs;
    let target = target_speed(still, playing, hold, backdrop.energy);
    if first {
        backdrop.speed = target;
    }
    backdrop.speed += (target - backdrop.speed) * ease(dt, PLAY_EASE_S);
    // Held with the paused music, the flow eases to a stop and then stays
    // exactly where it is, so the frame holds and nothing more is drawn.
    let settling = hold && (backdrop.speed > SETTLED || backdrop.play > SETTLED);
    if hold && !settling {
        backdrop.speed = 0.0;
        backdrop.play = 0.0;
    }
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
        if runs {
            video.clock += f64::from(dt);
            video.index = ((video.clock * f64::from(video.fps)) as usize) % video.frames.len();
            // Kawarp's video smoothing: ease towards the current frame with
            // a 100 ms response, as Spicy runs it, so the warped picture
            // drifts between frames rather than stepping at the loop's rate.
            let target = &video.frames[video.index];
            let response = ease(dt, VIDEO_SMOOTHING_S);
            // The loop's own rate is below the display's, so once the
            // smoothing settles on the current frame there is nothing new to
            // upload; skipping the set saves a full texture upload per frame.
            // The texture holds bytes, so it changes only when a channel's
            // byte does.
            let mut moved = false;
            if video.shown.len() == target.pixels().len() {
                for (shown, pixel) in video.shown.iter_mut().zip(target.pixels()) {
                    let goal = pixel.to_array();
                    for (channel, value) in shown.iter_mut().zip(goal) {
                        let before = *channel as u8;
                        *channel += (f32::from(value) - *channel) * response;
                        if *channel as u8 != before {
                            moved = true;
                        }
                    }
                }
            } else {
                video.shown = target
                    .pixels()
                    .iter()
                    .map(|pixel| pixel.to_array().map(f32::from))
                    .collect();
                moved = true;
            }
            if moved && let Some(texture) = &mut video.texture {
                let image = egui::ColorImage::new(
                    target.resolution(),
                    video
                        .shown
                        .iter()
                        .map(|[r, g, b, a]| {
                            Color32::from_rgba_premultiplied(*r as u8, *g as u8, *b as u8, *a as u8)
                        })
                        .collect(),
                );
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
    // Nothing to move without a picture; its arrival wakes the window.
    let still = still || backdrop.blank();
    drop(backdrop);
    // Below full Canvas Blur the loop itself plays over Kawarp's cover,
    // really blurred; the cover's player gives its frames, or none in low
    // performance and reduced motion.
    let share = canvas_share(app.settings.lyrics_canvas_blur);
    if app.settings.lyrics_canvas && share < 1.0 {
        let painter = ui.painter().with_clip_rect(rect);
        for (texture, alpha) in super::canvas_cover::backdrop_frames(app, ui) {
            let plan = ambient_plan(share, rect, texture.resolution(), filter, alpha);
            super::gpu::canvas_ambient(&painter, rect, texture.id(), plan);
        }
    }
    let fps_cap = super::frame::cap(&app.settings);
    let video = video_frame.is_some();
    match next_frame(crossfading || mixing, still, playing, hold, settling, video) {
        Next::Frame => {
            super::frame::request(&ctx, fps_cap, super::frame::full_rate(app.screen_hz));
        }
        Next::Drift => {
            // Paused, a tenth of the speed: 20 frames a second look the same.
            super::frame::request(&ctx, fps_cap, std::time::Duration::from_millis(50));
        }
        Next::Rest => {}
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

    #[test]
    fn paused_with_the_music_the_flow_stops_and_asks_for_no_frames() {
        assert_eq!(target_speed(false, false, true, 0.5), 0.0);
        assert_eq!(target_speed(false, false, false, 0.5), PAUSED_RATE);
        assert!(target_speed(false, true, false, 0.5) >= BASE_RATE);
        assert_eq!(target_speed(true, true, false, 0.5), 0.0);
        // Easing to a stop takes frames; once it rests it asks for none.
        assert_eq!(
            next_frame(false, false, false, true, true, true),
            Next::Frame
        );
        assert_eq!(
            next_frame(false, false, false, true, false, true),
            Next::Rest
        );
        assert_eq!(
            next_frame(false, false, false, true, false, false),
            Next::Rest
        );
        // Without the setting the paused flow drifts on, and a Canvas loops.
        assert_eq!(
            next_frame(false, false, false, false, false, false),
            Next::Drift
        );
        assert_eq!(
            next_frame(false, false, false, false, false, true),
            Next::Frame
        );
        assert_eq!(
            next_frame(false, false, true, false, false, false),
            Next::Frame
        );
        // A crossfade between pictures still runs to its end.
        assert_eq!(
            next_frame(true, false, false, true, false, false),
            Next::Frame
        );
        assert_eq!(
            next_frame(false, true, true, false, false, false),
            Next::Rest
        );
    }

    /// With no cover there is only black to show, which rests even while
    /// the music plays.
    #[test]
    fn a_backdrop_without_a_picture_asks_for_no_frames() {
        let mut backdrop = Backdrop::default();
        assert!(backdrop.blank());
        assert_eq!(
            next_frame(false, backdrop.blank(), true, false, false, false),
            Next::Rest
        );
        let ctx = egui::Context::default();
        backdrop.next = Some(ctx.load_texture(
            "cover",
            egui::ColorImage::filled([1, 1], Color32::RED),
            egui::TextureOptions::LINEAR,
        ));
        assert!(!backdrop.blank());
        assert_eq!(
            next_frame(false, backdrop.blank(), true, false, false, false),
            Next::Frame
        );
    }

    #[test]
    fn the_glow_softens_by_a_tenth_of_the_page() {
        // Eight Kawase passes: a variance of 172 texels² across 128.
        assert!((glow_sigma() - 172.0_f32.sqrt() / 128.0).abs() < 1e-6);
        assert!((0.10..0.11).contains(&glow_sigma()));
    }

    #[test]
    fn canvas_blur_below_full_plays_the_loop_itself() {
        let page = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
        let portrait = [720, 1280];
        // At 0% the loop is sharp, unzoomed, ungraded but for brightness,
        // and covers the wide page from its middle.
        let sharp = ambient_plan(0.0, page, portrait, (2.5, 0.65), 1.0);
        assert_eq!(sharp.passes, 0);
        assert_eq!(sharp.filter, (1.0, 0.65));
        assert!((sharp.uv.width() - 1.0).abs() < 1e-5);
        let shown = (720.0 / 1280.0) / (1600.0 / 900.0);
        assert!((sharp.uv.height() - shown).abs() < 1e-5);
        assert!((sharp.uv.center().y - 0.5).abs() < 1e-5);
        assert_eq!(sharp.buffer, None);
        // A light blur keeps the loop's own size instead of crushing it to
        // the glow's 256-wide buffer.
        let light = ambient_plan(0.10, page, portrait, (2.5, 0.65), 1.0);
        assert_eq!(light.buffer, Some((720, 1280)));
        // Towards 100% it softens, zooms and saturates like the glow, every
        // pass within the kernel's reach.
        let soft = ambient_plan(0.99, page, portrait, (2.5, 0.65), 0.5);
        let total = soft.sigma * (soft.passes as f32).sqrt();
        assert!((total - glow_sigma() * 0.99 * AMBIENT_WIDTH).abs() < 1e-3);
        assert!(soft.sigma <= AMBIENT_MAX_SIGMA);
        assert!(soft.passes >= 2);
        assert_eq!(soft.buffer, Some((256, 144)));
        assert!((soft.uv.width() - 1.0 / (1.0 + 0.3 * 0.99)).abs() < 1e-4);
        assert!((soft.filter.0 - (1.0 + 1.5 * 0.99)).abs() < 1e-5);
        assert_eq!(soft.alpha, 0.5);
        // A tall page shows the loop's full height and crops its sides.
        let tall = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 900.0));
        let narrow = ambient_plan(0.0, tall, portrait, (2.5, 0.65), 1.0);
        assert!((narrow.uv.height() - 1.0).abs() < 1e-5);
        assert!(narrow.uv.width() < 1.0);
    }

    #[test]
    fn canvas_blur_maps_its_percent_to_the_glow() {
        assert_eq!(canvas_share(100), 1.0);
        assert_eq!(canvas_share(250), 1.0);
        assert_eq!(canvas_share(0), 0.0);
        assert!((canvas_share(40) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn a_held_flow_comes_to_rest_within_a_few_seconds() {
        let dt = 1.0 / 60.0;
        let mut speed = BASE_RATE + ENERGY_RATE;
        let mut play = 1.0_f32;
        let mut frames = 0;
        while speed > SETTLED || play > SETTLED {
            speed += (0.0 - speed) * ease(dt, PLAY_EASE_S);
            play += (0.0 - play) * ease(dt, PLAY_EASE_S);
            frames += 1;
            assert!(frames < 60 * 5, "still easing after five seconds");
        }
    }
}
