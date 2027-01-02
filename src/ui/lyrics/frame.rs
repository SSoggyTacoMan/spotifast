//! When the lyrics surfaces ask for their next frame. The stage, Kawarp and
//! the Canvas each ask while they move; with Spicy's Limit Frame Rate on
//! they ask on one shared beat at the chosen rate instead, as Spicy's single
//! capped animation loop runs its animator and backgrounds together. Each
//! surface steps by the real time between frames, so a lower rate draws
//! fewer frames without slowing anything down. Input still wakes the window
//! at once: only these animation requests are capped.

use std::time::Duration;

use crate::settings::Settings;

/// Spicy's Frame Rate slider: 15 to 240 frames a second.
pub const MIN_FPS_CAP: u32 = 15;
pub const MAX_FPS_CAP: u32 = 240;

/// The frame rate the lyrics animations are held to, when Limit Frame Rate
/// is on. A value from an edited file is brought into the slider's range.
pub fn cap(settings: &Settings) -> Option<u32> {
    settings
        .lyrics_fps_cap_enabled
        .then(|| settings.lyrics_fps_cap.clamp(MIN_FPS_CAP, MAX_FPS_CAP))
}

/// The longest step an animation takes in one frame: a thirtieth of a
/// second, or one capped frame when the cap is slower than that, so motion
/// keeps its speed at a low cap.
pub fn longest_step(cap: Option<u32>) -> f32 {
    let thirtieth = 1.0 / 30.0;
    cap.map_or(thirtieth, |fps| (1.0 / fps as f32).max(thirtieth))
}

/// The wait before the next frame of a surface that moves at the display's
/// own rate, on a screen refreshing `screen_hz` times a second (0 while that
/// is unknown, taken as 60).
///
/// It is half a refresh, because the wait is counted from inside the frame
/// that asks: a wait of a whole refresh ends that much later than the next
/// one and misses it. Ending early costs nothing where presenting a frame
/// waits for the display, and where it does not the wait still holds the
/// lyrics to twice the display's rate.
pub fn full_rate(screen_hz: u32) -> Duration {
    Duration::from_secs_f64(0.5 / f64::from(screen_hz.clamp(60, 360)))
}

/// Whether a request for a frame `uncapped` from now is held to the cap's
/// beat: it is when the cap is on and the request would come sooner.
fn on_beat(cap: Option<u32>, uncapped: Duration) -> Option<u32> {
    cap.filter(|fps| uncapped.as_secs_f64() < 1.0 / f64::from(*fps))
}

/// Asks for the next animation frame, `uncapped` from now when the cap is
/// off or already slower than that request.
pub fn request(ctx: &egui::Context, cap: Option<u32>, uncapped: Duration) {
    match on_beat(cap, uncapped) {
        Some(fps) => {
            crate::theme::frame_on_beat(ctx, egui::Id::unique("lyrics-animation-frame"), fps)
        }
        None => ctx.request_repaint_after(uncapped),
    }
}

/// Whether a Canvas loop runs: always while the music plays, and while it
/// is paused only when Pause with the Music is off.
pub fn loop_runs(settings: &Settings, playing: bool) -> bool {
    playing || !settings.lyrics_pause_with_music
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cap_is_off_by_default_and_kept_in_the_slider_range() {
        let mut settings = Settings::default();
        assert_eq!(cap(&settings), None);
        settings.lyrics_fps_cap_enabled = true;
        assert_eq!(cap(&settings), Some(60));
        settings.lyrics_fps_cap = 1;
        assert_eq!(cap(&settings), Some(MIN_FPS_CAP));
        settings.lyrics_fps_cap = 10_000;
        assert_eq!(cap(&settings), Some(MAX_FPS_CAP));
    }

    #[test]
    fn a_capped_request_waits_for_the_beat() {
        let every_frame = Duration::from_millis(8);
        assert_eq!(on_beat(None, every_frame), None);
        assert_eq!(on_beat(Some(60), every_frame), Some(60));
        assert_eq!(on_beat(Some(30), Duration::from_millis(10)), Some(30));
        // Low performance's 33 ms is already slower than a 60 fps cap.
        assert_eq!(on_beat(Some(60), Duration::from_millis(33)), None);
        assert_eq!(on_beat(Some(15), Duration::from_millis(33)), Some(15));
    }

    /// The wait leaves half a refresh for the frame that asked, whatever the
    /// display's rate, and a 60 Hz or unknown one keeps to about 8 ms.
    #[test]
    fn the_full_rate_waits_half_a_refresh() {
        let ms = |hz| full_rate(hz).as_secs_f64() * 1_000.0;
        assert!((ms(60) - 8.333).abs() < 0.01);
        assert!((ms(120) - 4.167).abs() < 0.01);
        assert!((ms(240) - 2.083).abs() < 0.01);
        assert_eq!(full_rate(0), full_rate(60), "unknown");
        assert_eq!(full_rate(30), full_rate(60), "no slower than 60");
        // Limit Frame Rate still holds it.
        assert_eq!(on_beat(Some(60), full_rate(120)), Some(60));
    }

    #[test]
    fn a_low_cap_takes_longer_steps_so_motion_keeps_its_speed() {
        assert!((longest_step(None) - 1.0 / 30.0).abs() < 1e-6);
        assert!((longest_step(Some(120)) - 1.0 / 30.0).abs() < 1e-6);
        assert!((longest_step(Some(15)) - 1.0 / 15.0).abs() < 1e-6);
    }

    #[test]
    fn a_paused_loop_holds_only_with_the_music() {
        let mut settings = Settings::default();
        assert!(settings.lyrics_pause_with_music);
        assert!(loop_runs(&settings, true));
        assert!(!loop_runs(&settings, false));
        settings.lyrics_pause_with_music = false;
        assert!(loop_runs(&settings, false));
    }
}
