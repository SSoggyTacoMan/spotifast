//! RustiSpot's internals, exposed so diagnostics and tests can reach them.

/// The app's own identity, apart from upstream Spotifast's, so both install
/// side by side.
pub const APP_NAME: &str = "RustiSpot";
pub const APP_ID: &str = "com.ssoggy.RustiSpot";
pub const DESKTOP_ID: &str = "rustispot";

pub mod account_cache;
pub mod api;
pub mod app;
#[cfg(target_os = "linux")]
pub mod appearance;
pub mod auth;
pub mod autoscroll;
pub mod backend;
pub mod bidi;
pub mod canvas;
pub mod cast;
pub mod credentials;
#[cfg(any(test, feature = "demo"))]
pub mod demo;
pub mod device_history;
pub mod dj;
pub mod emoji;
pub mod eq;
pub mod history;
pub mod http;
#[cfg(target_os = "linux")]
pub mod hyprland;
pub mod i18n;
pub mod images;
pub mod liked;
pub mod limiter;
pub mod link;
pub mod local_tags;
pub mod look;
pub mod lyrics;
#[cfg(target_os = "macos")]
pub mod mac_links;
pub mod mac_menu;
#[cfg(target_os = "macos")]
pub mod mac_notch;
#[cfg(target_os = "macos")]
mod mac_status;
#[cfg(target_os = "macos")]
mod mac_symbols;
#[cfg(target_os = "macos")]
pub mod mac_touchbar_crash_guard;
pub mod made_for_you;
pub mod milkdrop;
pub mod model;
pub mod motion;
pub mod new_releases;
pub mod notch;
pub mod observability;
pub mod opener;
pub mod paths;
pub mod player;
pub mod playlist_cover;
pub mod power;
pub mod prerelease;
pub mod resample;
pub mod session_reads;
pub mod settings;
pub mod single_instance;
pub mod sink;
pub mod skin;
pub mod skin_previews;
pub mod soloist;
pub mod sonos;
mod storage;
#[cfg(any(target_os = "macos", test))]
mod symbols;
pub mod system_fonts;
pub mod terminate;
pub mod theme;
pub mod thumbbar;
mod tray;
pub mod ui;
pub mod updates;
pub mod util;
pub mod vis;
pub mod winamp;
pub mod window;
pub mod zeroconf;

/// Frees the lyrics renderer's graphics objects as its window goes away, while
/// that window's OpenGL context is still current. The window layer keeps the
/// long-lived app, so it owns this moment rather than the app itself.
pub fn release_lyrics_gpu(ctx: &egui::Context, gl: &eframe::glow::Context) {
    ui::lyrics::release_gpu(ctx, gl);
}
