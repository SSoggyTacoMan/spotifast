//! Spotifast desktop command.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod entrypoint;

fn main() -> eframe::Result<()> {
    // Keep the guard alive for the whole run so queued events flush on exit.
    let _sentry = spotifast::observability::init();
    entrypoint::run()
}
