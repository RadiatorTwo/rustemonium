//! Pandemonium!'s launcher: recomp_kit's launcher (installs from the CD or an image of it, the
//! settings of `Game::options`, Play; no backups: the game has no saves) in this game's own look
//! (look.rs). It goes next to the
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
    l.icon = Some(look::icon());
    // no saves to back up: the game has only passwords
    l.saves = false;
    // l.tabs: the game's own tools, after the launcher's tabs
    launcher::run(l)
}
