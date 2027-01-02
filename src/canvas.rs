//! Spotify Canvas lookup and caching via the Spicy Lyrics Canvas service.
//!
//! Canvas is a short looping portrait video for a track. Looking up a canvas
//! is best-effort and failures fall back cleanly to static album artwork.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use image::RgbaImage;
use mp4::{Mp4Reader, TrackType};
use openh264::decoder::{DecodeOptions, Decoder, Flush};
use openh264::formats::YUVSource as _;
use serde::{Deserialize, Serialize};

pub const BASE_URL: &str = "https://regional.canvasstore.slnode.spicylyrics.org";
/// Spotify's own GraphQL endpoint, asked with the playback session's tokens.
const PATHFINDER_URL: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
/// The web player's persisted `canvas` query.
/// ponytail: fixed hash; when Spotify rotates it the lookup falls back to the
/// Spicy service. Read it from the web player's bundle if that gets common.
const CANVAS_QUERY_HASH: &str = "575138ab27cd5c1b3e54da54d0a7cc8d85485402de26340c2145f0f6bb5e7a9f";
/// How long a lookup waits for the playback session at startup.
const SESSION_WAIT: Duration = Duration::from_secs(10);
/// How long a negative result (track has no canvas) is remembered before retrying.
pub const MISS_TTL_MS: u64 = 24 * 60 * 60 * 1000;
/// Initial pause after a network or service error.
pub const FAILURE_PAUSE_MS: u64 = 60 * 1000;
/// Maximum backoff pause after repeated failures.
pub const MAX_FAILURE_PAUSE_MS: u64 = 30 * 60 * 1000;
/// Delay before retrying a failed attempt.
pub const RETRY_DELAY_MS: u64 = 1500;

/// Spotify track IDs are 22 base-62 ASCII characters.
pub fn is_track_id(id: &str) -> bool {
    id.len() == 22 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

fn is_video_url(url: &str) -> bool {
    url.starts_with("https://")
        && url
            .split('?')
            .next()
            .is_some_and(|clean| clean.to_ascii_lowercase().ends_with(".mp4"))
}

fn current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Found(String),
    None,
}

/// Parses the service's JSON response for a track ID.
pub fn parse_canvas_response(json: &str, track_id: &str) -> Option<Answer> {
    let root: serde_json::Value = serde_json::from_str(json).ok()?;
    let data = root.get("data")?.as_object()?;
    let entry = data.get(track_id)?;
    if entry.is_null() {
        return Some(Answer::None);
    }
    let obj = entry.as_object()?;
    if obj.contains_key("error") {
        return None;
    }
    if let Some(url) = obj.get("url").and_then(|v| v.as_str())
        && is_video_url(url)
    {
        return Some(Answer::Found(url.to_string()));
    }
    Some(Answer::None)
}

/// Reads Pathfinder's `canvas` answer: `data.trackUnion.canvas` is the
/// track's Canvas, or null when it has none. No `trackUnion` is a failure.
pub fn parse_pathfinder_response(root: &serde_json::Value) -> Option<Answer> {
    let track = root.pointer("/data/trackUnion")?;
    if track.is_null() {
        return None;
    }
    let url = track
        .get("canvas")
        .and_then(|canvas| canvas.get("url"))
        .and_then(serde_json::Value::as_str);
    Some(match url {
        Some(url) if is_video_url(url) => Answer::Found(url.to_string()),
        _ => Answer::None,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MemoEntry {
    url: String,
    at: u64,
}

/// A decoded Canvas loop: small RGBA frames in display order and how many
/// play in a second.
pub struct Video {
    pub frames: Vec<RgbaImage>,
    pub fps: f32,
}

/// A decoded Canvas loop, already blurred into the square 128×128 images the
/// Kawarp shader samples. Decoding and blurring happen off the UI thread.
pub struct BlurredVideo {
    pub frames: Vec<egui::ColorImage>,
    pub fps: f32,
}

/// downsample, then `passes` Kawase passes (taps at ±(i + 0.5) texels), the
/// separable form of `KawarpBlurCore.processFast`.
pub fn blur_frame(image: &image::RgbaImage, passes: usize) -> egui::ColorImage {
    const N: usize = 128;
    let (w, h) = (image.width() as usize, image.height() as usize);
    let raw = image.as_raw();
    let sample = |x: f32, y: f32, c: usize| -> f32 {
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let clampx = |v: f32| (v as isize).clamp(0, w as isize - 1) as usize;
        let clampy = |v: f32| (v as isize).clamp(0, h as isize - 1) as usize;
        let (xa, xb, ya, yb) = (clampx(x0), clampx(x0 + 1.0), clampy(y0), clampy(y0 + 1.0));
        let at = |x: usize, y: usize| f32::from(raw[(y * w + x) * 4 + c]) / 255.0;
        let top = at(xa, ya) + (at(xb, ya) - at(xa, ya)) * fx;
        let bottom = at(xa, yb) + (at(xb, yb) - at(xa, yb)) * fx;
        top + (bottom - top) * fy
    };
    let mut read = vec![0.0_f32; N * N * 4];
    for y in 0..N {
        let v = (y as f32 + 0.5) / N as f32;
        for x in 0..N {
            let u = (x as f32 + 0.5) / N as f32;
            for c in 0..4 {
                read[(y * N + x) * 4 + c] = sample(u * w as f32 - 0.5, v * h as f32 - 0.5, c);
            }
        }
    }
    let mut temp = vec![0.0_f32; N * N * 4];
    let last = N as isize - 1;
    let at = |v: isize| v.clamp(0, last) as usize;
    for i in 0..passes.clamp(1, 40) as isize {
        for y in 0..N {
            for x in 0..N as isize {
                let taps = [at(x - i - 1), at(x - i), at(x + i), at(x + i + 1)];
                for c in 0..4 {
                    temp[(y * N + x as usize) * 4 + c] =
                        taps.iter().map(|t| read[(y * N + t) * 4 + c]).sum::<f32>() * 0.25;
                }
            }
        }
        for y in 0..N as isize {
            let taps = [at(y - i - 1), at(y - i), at(y + i), at(y + i + 1)];
            for x in 0..N {
                for c in 0..4 {
                    read[(y as usize * N + x) * 4 + c] =
                        taps.iter().map(|t| temp[(t * N + x) * 4 + c]).sum::<f32>() * 0.25;
                }
            }
        }
    }
    let bytes: Vec<u8> = read
        .iter()
        .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect();
    egui::ColorImage::from_rgba_unmultiplied([N, N], &bytes)
}

/// Canvas frames kept this wide and tall (a 9:16 loop; the blur hides the
/// resolution) at about this many a second.
const VIDEO_WIDTH: u32 = 96;
const VIDEO_HEIGHT: u32 = 171;
const VIDEO_FPS: f32 = 25.0;

/// Decodes a Canvas MP4 into small RGBA frames, or `None` when it cannot be
/// read. Runs off the UI thread; best effort, like the lookup.
pub fn decode_video(bytes: &[u8]) -> Option<Video> {
    let size = bytes.len() as u64;
    let mut mp4 = Mp4Reader::read_header(Cursor::new(bytes), size).ok()?;
    let track = mp4
        .tracks()
        .values()
        .find(|track| track.track_type().ok() == Some(TrackType::Video))?;
    let id = track.track_id();
    let rate = track.frame_rate() as f32;
    let skip = (rate / VIDEO_FPS).round().max(1.0) as usize;
    let sps = track.sequence_parameter_set().ok()?.to_vec();
    let pps = track.picture_parameter_set().ok()?.to_vec();
    let samples = mp4.sample_count(id).ok()?;
    let mut decoder = Decoder::new().ok()?;
    let mut frames = Vec::new();
    let mut seen = 0usize;
    for index in 1..=samples {
        let Some(sample) = mp4.read_sample(id, index).ok().flatten() else {
            continue;
        };
        let packet = annex_b(&sps, &pps, &sample.bytes);
        if let Ok(Some(yuv)) = decoder.decode_with_options(
            &packet,
            DecodeOptions::new().flush_after_decode(Flush::NoFlush),
        ) {
            push_frame(&mut frames, &mut seen, skip, &yuv);
        }
    }
    if let Ok(rest) = decoder.flush_remaining() {
        for yuv in rest {
            push_frame(&mut frames, &mut seen, skip, &yuv);
        }
    }
    if frames.is_empty() {
        return None;
    }
    Some(Video {
        frames,
        fps: rate / skip as f32,
    })
}

fn push_frame(
    frames: &mut Vec<RgbaImage>,
    seen: &mut usize,
    skip: usize,
    yuv: &openh264::decoder::DecodedYUV<'_>,
) {
    if (*seen).is_multiple_of(skip) {
        frames.push(small_frame(yuv, VIDEO_WIDTH, VIDEO_HEIGHT));
    }
    *seen += 1;
}

/// Samples a decoded YUV frame straight down to `width` by `height`, without
/// making a full-size RGBA copy first. A blurred backdrop cannot use more,
/// and the per-pixel conversion is cheap even in a development build.
fn small_frame(yuv: &openh264::decoder::DecodedYUV<'_>, width: u32, height: u32) -> RgbaImage {
    let (source_w, source_h) = yuv.dimensions();
    let (y_stride, u_stride, v_stride) = yuv.strides();
    let (y_plane, u_plane, v_plane) = (yuv.y(), yuv.u(), yuv.v());
    let mut out = vec![0u8; (width * height * 4) as usize];
    let chroma_w = (source_w / 2).max(1);
    let chroma_h = (source_h / 2).max(1);
    for y in 0..height {
        let source_y = (y as usize * source_h / height as usize).min(source_h - 1);
        for x in 0..width {
            let source_x = (x as usize * source_w / width as usize).min(source_w - 1);
            let luma = (y_plane[source_y * y_stride + source_x] as f32 - 16.0) * 1.164;
            let (cx, cy) = (
                (source_x / 2).min(chroma_w - 1),
                (source_y / 2).min(chroma_h - 1),
            );
            let u = u_plane[cy * u_stride + cx] as f32 - 128.0;
            let v = v_plane[cy * v_stride + cx] as f32 - 128.0;
            let at = ((y * width + x) * 4) as usize;
            out[at] = (luma + 1.596 * v).clamp(0.0, 255.0) as u8;
            out[at + 1] = (luma - 0.392 * u - 0.813 * v).clamp(0.0, 255.0) as u8;
            out[at + 2] = (luma + 2.017 * u).clamp(0.0, 255.0) as u8;
            out[at + 3] = 255;
        }
    }
    RgbaImage::from_raw(width, height, out).expect("the frame is the right size")
}

/// A sample's length-prefixed AVCC NAL units, with SPS and PPS, as the Annex B
/// stream OpenH264 decodes. An already-Annex-B sample is passed through.
fn annex_b(sps: &[u8], pps: &[u8], sample: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(sample.len() + sps.len() + pps.len() + 32);
    for nal in [sps, pps] {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(nal);
    }
    if sample.starts_with(&[0, 0, 0, 1]) {
        out.extend_from_slice(sample);
        return out;
    }
    let mut at = 0;
    while at + 4 <= sample.len() {
        let len = u32::from_be_bytes([sample[at], sample[at + 1], sample[at + 2], sample[at + 3]])
            as usize;
        at += 4;
        if len == 0 || at + len > sample.len() {
            break;
        }
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&sample[at..at + len]);
        at += len;
    }
    out
}

/// The largest portrait frame the cover and the panel stage are decoded
/// to: a 9:16 Canvas at full source size.
const FRAME_WIDTH: usize = 720;
const FRAME_HEIGHT: usize = 1280;
/// Where the crop begins above centre, as a fraction of the room to move it:
/// Canvases keep the subject in the upper half (Spicy's own 0.4).
const CROP_FROM_TOP: (usize, usize) = (2, 5);
/// How long without a paint before the decoder stops: a closed panel should
/// not keep a core busy.
const VISIBLE_MS: u64 = 1_500;

/// A Canvas loop streamed frame by frame for the cover art. The video is
/// decoded on its own thread, so the whole loop is never held in memory and
/// the UI thread only uploads the portrait frame it shows.
pub struct Stream {
    frames: std::sync::mpsc::Receiver<egui::ColorImage>,
    control: Arc<StreamControl>,
}

struct StreamControl {
    playing: AtomicBool,
    touched: AtomicU64,
    stop: AtomicBool,
    epoch: Instant,
    /// Whether a new frame calls `wake`.
    wakes: AtomicBool,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Stream {
    /// Starts decoding `bytes` on a worker thread. The worker waits until
    /// the stream is painted, decodes one frame even while paused, and
    /// decodes ahead only while the song plays. It calls `wake` from its own
    /// thread for each frame it hands over, so nothing has to poll for one.
    /// `None` only when a thread cannot be started.
    pub fn start(bytes: Arc<[u8]>, wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let control = Arc::new(StreamControl::new(wake));
        control.touch();
        let (tx, frames) = std::sync::mpsc::sync_channel(1);
        let worker = Arc::clone(&control);
        std::thread::Builder::new()
            .name("canvas-cover".into())
            .spawn(move || stream_frames(&bytes, &worker, &tx))
            .ok()?;
        Some(Self { frames, control })
    }

    /// Whether the song is playing: a paused cover holds its frame instead of
    /// decoding ahead.
    pub fn set_playing(&self, playing: bool) {
        self.control.playing.store(playing, Ordering::Relaxed);
    }

    /// Whether each new frame wakes the window. Off while the caller asks
    /// for its frames on a beat of its own.
    pub fn set_wakes(&self, wakes: bool) {
        self.control.wakes.store(wakes, Ordering::Relaxed);
    }

    /// Marks the cover as painted now, so the worker keeps decoding while it
    /// is on screen.
    pub fn touch(&self) {
        self.control.touch();
    }

    /// The newest decoded frame, with older ones that arrived between paints
    /// dropped.
    pub fn next_frame(&self) -> Option<egui::ColorImage> {
        let mut newest = None;
        while let Ok(frame) = self.frames.try_recv() {
            newest = Some(frame);
        }
        newest
    }
}

impl StreamControl {
    fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            playing: AtomicBool::new(false),
            touched: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            epoch: Instant::now(),
            wakes: AtomicBool::new(true),
            wake: Box::new(wake),
        }
    }

    fn touch(&self) {
        let now = self.epoch.elapsed().as_millis() as u64;
        self.touched.store(now, Ordering::Relaxed);
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.control.stop.store(true, Ordering::Relaxed);
    }
}

/// Waits until the cover is painted, and the song is playing (or the first
/// frame is wanted while paused, so a paused song still shows one); `false`
/// when the stream was dropped.
fn wait_ready(control: &StreamControl, allow_paused: bool) -> bool {
    loop {
        if control.stop.load(Ordering::Relaxed) {
            return false;
        }
        let elapsed = control.epoch.elapsed().as_millis() as u64;
        let touched = control.touched.load(Ordering::Relaxed);
        if (control.playing.load(Ordering::Relaxed) || allow_paused)
            && elapsed.saturating_sub(touched) < VISIBLE_MS
        {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Hands `image` over and wakes the window for it. `false` when the last one
/// is still waiting to be painted: this one is dropped, and the wake already
/// asked for stands.
fn hand_over(
    control: &StreamControl,
    frames: &std::sync::mpsc::SyncSender<egui::ColorImage>,
    image: egui::ColorImage,
) -> bool {
    let sent = frames.try_send(image).is_ok();
    if sent && control.wakes.load(Ordering::Relaxed) {
        (control.wake)();
    }
    sent
}

/// Decodes a Canvas loop at its own pace, handing over one portrait frame at a
/// time. A whole loop is read from the first sample again when it ends, which
/// is what makes the loop repeat.
fn stream_frames(
    bytes: &Arc<[u8]>,
    control: &Arc<StreamControl>,
    frames: &std::sync::mpsc::SyncSender<egui::ColorImage>,
) {
    let size = bytes.len() as u64;
    let mut sent = false;
    loop {
        if !wait_ready(control, !sent) {
            return;
        }
        let Ok(mut mp4) = Mp4Reader::read_header(Cursor::new(&bytes[..]), size) else {
            return;
        };
        let Some(track) = mp4
            .tracks()
            .values()
            .find(|track| track.track_type().ok() == Some(TrackType::Video))
        else {
            return;
        };
        let id = track.track_id();
        let rate = (track.frame_rate() as f32).max(1.0);
        let Ok(sps) = track.sequence_parameter_set().map(|set| set.to_vec()) else {
            return;
        };
        let Ok(pps) = track.picture_parameter_set().map(|set| set.to_vec()) else {
            return;
        };
        let Ok(samples) = mp4.sample_count(id) else {
            return;
        };
        if samples == 0 {
            return;
        }
        let Ok(mut decoder) = Decoder::new() else {
            return;
        };
        let mut scratch = Vec::new();
        let period = Duration::from_secs_f32(1.0 / rate);
        let mut due = Instant::now();
        for index in 1..=samples {
            let waited_from = Instant::now();
            if !wait_ready(control, !sent) {
                return;
            }
            // A pause does not make the rest of the loop race to catch up.
            due += waited_from.elapsed();
            // Nor does a stall: in the background the system throttles this
            // thread's sleeps, and a deadline left far behind would play the
            // frames it missed at full speed once the window is back.
            let now = Instant::now();
            if now.saturating_duration_since(due) > period * 2 {
                due = now;
            }
            if let Some(delay) = due.checked_duration_since(Instant::now()) {
                std::thread::sleep(delay);
            }
            due += period;
            let Some(sample) = mp4.read_sample(id, index).ok().flatten() else {
                continue;
            };
            let packet = annex_b(&sps, &pps, &sample.bytes);
            if let Ok(Some(yuv)) = decoder.decode_with_options(
                &packet,
                DecodeOptions::new().flush_after_decode(Flush::NoFlush),
            ) && let Some(image) = portrait_frame(&yuv, &mut scratch)
                && hand_over(control, frames, image)
            {
                sent = true;
            }
        }
        // The decoder can hold the last frames back until it is flushed.
        if let Ok(rest) = decoder.flush_remaining() {
            for yuv in &rest {
                if let Some(image) = portrait_frame(yuv, &mut scratch) {
                    hand_over(control, frames, image);
                }
            }
        }
        if let Some(delay) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(delay);
        }
    }
}

/// The portrait 9:16 crop a cover or the panel stage shows of a frame, no
/// larger than [`FRAME_WIDTH`] by [`FRAME_HEIGHT`], its top a little above
/// centre.
fn portrait_box(width: usize, height: usize) -> (usize, usize, usize, usize) {
    let source_aspect = width as f32 / height as f32;
    let portrait_aspect = 9.0 / 16.0;
    let (mut out_w, mut out_h) = if source_aspect > portrait_aspect {
        ((height as f32 * portrait_aspect).round() as usize, height)
    } else {
        (width, (width as f32 / portrait_aspect).round() as usize)
    };
    out_w = out_w.min(width).min(FRAME_WIDTH);
    out_h = out_h.min(height).min(FRAME_HEIGHT);
    let x = (width - out_w) / 2;
    let y = (height - out_h) * CROP_FROM_TOP.0 / CROP_FROM_TOP.1;
    (x, y, out_w, out_h)
}

/// Converts one decoded frame into the portrait picture the cover and the
/// panel stage use. The full RGBA frame is written with OpenH264's SIMD path,
/// then the portrait crop is copied out of it.
fn portrait_frame(
    yuv: &openh264::decoder::DecodedYUV<'_>,
    scratch: &mut Vec<u8>,
) -> Option<egui::ColorImage> {
    let (width, height) = yuv.dimensions();
    if width < 8 || height < 8 {
        return None;
    }
    scratch.resize(width * height * 4, 0);
    yuv.write_rgba8(scratch);
    let (x, y, out_w, out_h) = portrait_box(width, height);
    let mut pixels = Vec::with_capacity(out_w * out_h);
    for row in 0..out_h {
        let start = ((y + row) * width + x) * 4;
        pixels.extend(
            scratch[start..start + out_w * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| egui::Color32::from_rgb(pixel[0], pixel[1], pixel[2])),
        );
    }
    Some(egui::ColorImage::new([out_w, out_h], pixels))
}

pub struct SpotifyCanvasFinder {
    /// The app's HTTP handle, read at each request: at launch it is still
    /// restoring the proxy settings, and a client taken then would be none.
    http: crate::http::Http,
    memo_file: Option<PathBuf>,
    memo: Mutex<Option<HashMap<String, MemoEntry>>>,
    failed_at: Mutex<u64>,
    pause_ms: Mutex<u64>,
    /// The playback session, for asking Spotify itself first.
    session: Mutex<Option<librespot_core::Session>>,
}

impl SpotifyCanvasFinder {
    pub fn new(http: crate::http::Http, memo_file: Option<PathBuf>) -> Self {
        Self {
            http,
            memo_file,
            memo: Mutex::new(None),
            failed_at: Mutex::new(0),
            pause_ms: Mutex::new(0),
            session: Mutex::new(None),
        }
    }

    /// The playback session Spotify is asked through, once it is ready.
    pub fn set_session(&self, session: Option<librespot_core::Session>) {
        *self.session.lock().unwrap() = session;
    }

    fn live_session(&self) -> Option<librespot_core::Session> {
        self.session
            .lock()
            .unwrap()
            .clone()
            .filter(|session| !session.is_invalid())
    }

    /// The session, waiting a little for one at startup so the first song's
    /// Canvas is not given up before the session connects.
    async fn wait_for_session(&self) -> Option<librespot_core::Session> {
        let started = Instant::now();
        loop {
            if let Some(session) = self.live_session() {
                return Some(session);
            }
            if started.elapsed() >= SESSION_WAIT {
                return None;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    /// Spotify's own answer, through Pathfinder with the session's tokens;
    /// `None` when it could not be asked or did not answer.
    async fn ask_spotify(&self, track_id: &str) -> Option<Answer> {
        let Some(session) = self.wait_for_session().await else {
            log::debug!("canvas: no playback session to ask Spotify through");
            return None;
        };
        let login = session
            .login5()
            .auth_token()
            .await
            .inspect_err(|error| log::debug!("canvas: no login token: {error}"))
            .ok()?;
        let client_token = session
            .spclient()
            .client_token()
            .await
            .inspect_err(|error| log::debug!("canvas: no client token: {error}"))
            .ok()?;
        let query = serde_json::json!({
            "operationName": "canvas",
            "variables": {"trackUri": format!("spotify:track:{track_id}")},
            "extensions": {"persistedQuery": {"version": 1, "sha256Hash": CANVAS_QUERY_HASH}}
        });
        let response = self
            .http
            .client()
            .ok()?
            .post(PATHFINDER_URL)
            .bearer_auth(&login.access_token)
            .header("client-token", client_token)
            .json(&query)
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .inspect_err(|error| log::debug!("canvas: Spotify unreachable: {error}"))
            .ok()?;
        if !response.status().is_success() {
            log::debug!("canvas: Spotify answered {}", response.status());
            return None;
        }
        let body = response.json::<serde_json::Value>().await.ok()?;
        let answer = parse_pathfinder_response(&body);
        if answer.is_none() {
            log::debug!("canvas: Spotify's answer had no track: {body}");
        }
        answer
    }

    fn remember(&self, track_id: &str, url: &str, now: u64) {
        let mut guard = self.memo.lock().unwrap();
        let map = guard.get_or_insert_with(HashMap::new);
        map.insert(
            track_id.to_string(),
            MemoEntry {
                url: url.to_string(),
                at: now,
            },
        );
        self.save_memo(map);
    }

    fn load_memo(&self) -> HashMap<String, MemoEntry> {
        let mut guard = self.memo.lock().unwrap();
        if let Some(ref map) = *guard {
            return map.clone();
        }
        let mut loaded = HashMap::new();
        if let Some(ref path) = self.memo_file
            && let Ok(text) = std::fs::read_to_string(path)
            && let Ok(map) = serde_json::from_str::<HashMap<String, MemoEntry>>(&text)
        {
            loaded = map;
        }
        *guard = Some(loaded.clone());
        loaded
    }

    fn save_memo(&self, map: &HashMap<String, MemoEntry>) {
        if let Some(ref path) = self.memo_file {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string(map) {
                let tmp = path.with_extension("tmp");
                if std::fs::write(&tmp, json).is_ok() {
                    let _ = std::fs::rename(tmp, path);
                }
            }
        }
    }

    /// Finds a track's Spotify Canvas MP4 URL, or `None` if absent or failed.
    pub async fn find(&self, track_id: &str) -> Option<String> {
        if !is_track_id(track_id) {
            return None;
        }

        let now = current_time_ms();
        {
            let memo = self.load_memo();
            if let Some(entry) = memo.get(track_id) {
                if !entry.url.is_empty() {
                    return Some(entry.url.clone());
                }
                if now.saturating_sub(entry.at) < MISS_TTL_MS {
                    return None;
                }
            }
        }

        // Spotify itself first: the Spicy service sits behind a bot check
        // that a desktop client cannot pass.
        if let Some(answer) = self.ask_spotify(track_id).await {
            let url = match answer {
                Answer::Found(url) => url,
                Answer::None => String::new(),
            };
            self.remember(track_id, &url, now);
            return (!url.is_empty()).then_some(url);
        }

        let failed_at = *self.failed_at.lock().unwrap();
        let pause_ms = *self.pause_ms.lock().unwrap();
        if now.saturating_sub(failed_at) < pause_ms {
            return None;
        }

        let answer = self.ask_twice(track_id).await;
        match answer {
            Some(Answer::Found(url)) => {
                *self.pause_ms.lock().unwrap() = 0;
                self.remember(track_id, &url, now);
                Some(url)
            }
            Some(Answer::None) => {
                *self.pause_ms.lock().unwrap() = 0;
                self.remember(track_id, "", now);
                None
            }
            None => {
                let mut pause = self.pause_ms.lock().unwrap();
                *pause = if *pause == 0 {
                    FAILURE_PAUSE_MS
                } else {
                    (*pause * 2).clamp(FAILURE_PAUSE_MS, MAX_FAILURE_PAUSE_MS)
                };
                *self.failed_at.lock().unwrap() = now;
                None
            }
        }
    }

    /// Drops a cached canvas URL so it is re-queried next time.
    pub fn forget(&self, track_id: &str) {
        let mut guard = self.memo.lock().unwrap();
        if let Some(ref mut map) = *guard
            && map.remove(track_id).is_some()
        {
            self.save_memo(map);
        }
    }

    async fn ask_twice(&self, track_id: &str) -> Option<Answer> {
        for attempt in 0..2 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(RETRY_DELAY_MS)).await;
            }
            if let Ok(Some(answer)) = self.lookup(track_id).await {
                return Some(answer);
            }
        }
        None
    }

    async fn lookup(&self, track_id: &str) -> Result<Option<Answer>> {
        let url = format!("{BASE_URL}/provider/canvaslist/{track_id}");
        let client = self.http.client().map_err(anyhow::Error::msg)?;
        let response = client
            .get(&url)
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(5))
            .send()
            .await?;

        if response.status() == reqwest::StatusCode::BAD_REQUEST {
            return Ok(Some(Answer::None));
        }
        if !response.status().is_success() {
            return Ok(None);
        }

        let body = response.text().await?;
        Ok(parse_canvas_response(&body, track_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_id_validation() {
        assert!(is_track_id("4cOdK2wGLETKBW3PvgPWqT"));
        assert!(!is_track_id("short"));
        assert!(!is_track_id("4cOdK2wGLETKBW3PvgPWqT_too_long"));
        assert!(!is_track_id("4cOdK2wGLETKBW3PvgPWq-"));
    }

    #[test]
    fn parses_canvas_found() {
        let json = r#"{
            "data": {
                "4cOdK2wGLETKBW3PvgPWqT": {
                    "url": "https://canvas.scdn.co/video.mp4?sig=123",
                    "type": "video"
                }
            }
        }"#;
        assert_eq!(
            parse_canvas_response(json, "4cOdK2wGLETKBW3PvgPWqT"),
            Some(Answer::Found(
                "https://canvas.scdn.co/video.mp4?sig=123".into()
            ))
        );
    }

    #[test]
    fn parses_canvas_null_miss() {
        let json = r#"{
            "data": {
                "4cOdK2wGLETKBW3PvgPWqT": null
            }
        }"#;
        assert_eq!(
            parse_canvas_response(json, "4cOdK2wGLETKBW3PvgPWqT"),
            Some(Answer::None)
        );
    }

    #[test]
    fn parses_canvas_error_as_failure() {
        let json = r#"{
            "data": {
                "4cOdK2wGLETKBW3PvgPWqT": {
                    "error": "Not available"
                }
            }
        }"#;
        assert_eq!(parse_canvas_response(json, "4cOdK2wGLETKBW3PvgPWqT"), None);
    }

    #[test]
    fn parses_non_video_as_none() {
        let json = r#"{
            "data": {
                "4cOdK2wGLETKBW3PvgPWqT": {
                    "url": "https://canvas.scdn.co/image.jpeg"
                }
            }
        }"#;
        assert_eq!(
            parse_canvas_response(json, "4cOdK2wGLETKBW3PvgPWqT"),
            Some(Answer::None)
        );
    }

    #[test]
    fn reads_spotifys_own_canvas_answer() {
        let found = serde_json::json!({"data": {"trackUnion": {"canvas": {
            "url": "https://canvaz.scdn.co/upload/artist/x/video/y.cnvs.mp4",
            "type": "VIDEO_LOOPING_RANDOM"
        }}}});
        assert_eq!(
            parse_pathfinder_response(&found),
            Some(Answer::Found(
                "https://canvaz.scdn.co/upload/artist/x/video/y.cnvs.mp4".into()
            ))
        );
        let none = serde_json::json!({"data": {"trackUnion": {"canvas": null}}});
        assert_eq!(parse_pathfinder_response(&none), Some(Answer::None));
        let image = serde_json::json!({"data": {"trackUnion": {"canvas": {
            "url": "https://canvaz.scdn.co/still.jpg"
        }}}});
        assert_eq!(parse_pathfinder_response(&image), Some(Answer::None));
        let failed = serde_json::json!({"errors": [{"message": "PersistedQueryNotFound"}]});
        assert_eq!(parse_pathfinder_response(&failed), None);
        let empty = serde_json::json!({"data": {"trackUnion": null}});
        assert_eq!(parse_pathfinder_response(&empty), None);
    }

    #[test]
    fn junk_is_not_a_canvas_video() {
        assert!(decode_video(b"not an mp4").is_none());
    }

    #[test]
    fn the_portrait_crop_keeps_the_frame_above_centre() {
        assert_eq!(portrait_box(720, 1280), (0, 0, 720, 1280));
        // A larger 9:16 frame is cropped to the cap, not scaled.
        assert_eq!(portrait_box(1080, 1920), (180, 256, 720, 1280));
        assert_eq!(portrait_box(480, 854), (0, 0, 480, 853));
        // A square or landscape frame keeps a 9:16 strip from the middle.
        assert_eq!(portrait_box(720, 720), (157, 0, 405, 720));
        assert_eq!(portrait_box(1280, 720), (437, 0, 405, 720));
    }

    #[test]
    fn the_kawarp_blur_keeps_a_flat_colour_flat() {
        let image = RgbaImage::from_pixel(64, 64, image::Rgba([200, 40, 10, 255]));
        let blurred = blur_frame(&image, 8);
        assert_eq!(blurred.resolution(), [128, 128]);
        let pixel = blurred.pixels()[128 * 64 + 64];
        assert_eq!((pixel.r(), pixel.g(), pixel.b()), (200, 40, 10));
    }

    #[test]
    fn avcc_samples_become_annex_b_with_their_headers() {
        let sample = [0, 0, 0, 2, 0xAA, 0xBB, 0, 0, 0, 1, 0xCC];
        let out = annex_b(&[1, 2], &[3], &sample);
        assert_eq!(
            out,
            [
                0, 0, 0, 1, 1, 2, 0, 0, 0, 1, 3, 0, 0, 0, 1, 0xAA, 0xBB, 0, 0, 0, 1, 0xCC
            ]
        );
    }

    #[test]
    fn decodes_a_real_canvas_when_asked() {
        let Ok(path) = std::env::var("RUSTISPOT_CANVAS_MP4") else {
            return;
        };
        let bytes = std::fs::read(path).expect("the canvas file");
        let video = decode_video(&bytes).expect("the canvas decodes");
        assert!(video.frames.len() > 10, "{}", video.frames.len());
        assert!(video.fps > 5.0, "{}", video.fps);
        assert_eq!(
            (video.frames[0].width(), video.frames[0].height()),
            (VIDEO_WIDTH, VIDEO_HEIGHT)
        );
    }

    /// Nothing polls for the loop's frames, so each one handed over wakes the
    /// window once, and one dropped because the last is unpainted does not.
    #[test]
    fn a_frame_handed_over_wakes_the_window() {
        let woken = Arc::new(AtomicU64::new(0));
        let count = Arc::clone(&woken);
        let control = StreamControl::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let image = || egui::ColorImage::filled([2, 2], egui::Color32::RED);

        assert!(hand_over(&control, &tx, image()));
        assert_eq!(woken.load(Ordering::Relaxed), 1);
        assert!(!hand_over(&control, &tx, image()), "the last one waits");
        assert_eq!(woken.load(Ordering::Relaxed), 1);

        // With Limit Frame Rate on, the cover asks for its own frames.
        rx.try_recv().expect("the first frame");
        control.wakes.store(false, Ordering::Relaxed);
        assert!(hand_over(&control, &tx, image()));
        assert_eq!(woken.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn streams_portrait_cover_frames_when_asked() {
        let Ok(path) = std::env::var("RUSTISPOT_CANVAS_MP4") else {
            return;
        };
        let bytes: Arc<[u8]> = std::fs::read(path).expect("the canvas file").into();
        let stream = Stream::start(bytes, || {}).expect("a player");
        stream.set_playing(true);
        stream.touch();
        let started = Instant::now();
        let frame = loop {
            if let Some(frame) = stream.next_frame() {
                break frame;
            }
            assert!(
                started.elapsed() < Duration::from_secs(5),
                "no frame from the cover player"
            );
            std::thread::sleep(Duration::from_millis(10));
        };
        let [width, height] = frame.resolution();
        assert!(width < height, "{width}x{height}");
        assert!(width > 100, "{width}");
    }
}
