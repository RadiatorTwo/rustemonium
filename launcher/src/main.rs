//! Pandemonium!'s launcher: recomp_kit's launcher (installs from a CD image, the settings of
//! `Game::options`, backups, Play) in this game's own look (look.rs). It goes next to the
//! game's program:
//!
//! ```text
//! cargo build --release                                  (the game: target/release/rustemonium)
//! cargo build --release --manifest-path launcher/Cargo.toml
//! ```
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod look;

fn main() -> launcher::eframe::Result {
    let mut l = launcher::Launcher::new(&rustemonium::GAME, look::GameLook, "rustemonium");
    l.version = env!("CARGO_PKG_VERSION");
    // l.icon = Some(launcher::egui::IconData { rgba, width, height });
    // l.tabs: the game's own tools, after the launcher's tabs
    launcher::run(l)
}
