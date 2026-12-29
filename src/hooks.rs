//! Game functions replaced by Rust functions. A hook gets the guest's registers (`Cpu`); its
//! arguments are on the guest stack above the return address (`win32::platform::arg(c, k)`).
//! `call_original(c, address)` runs the game's own function (it pops the return address
//! itself); a hook that does not call it must pop the return address (and, for stdcall, the
//! arguments) and set eax itself.
//!
//! Addresses are the reference version's (`Us(0x...)`), `.at()` gives their place in the
//! version that runs. Write what you learn about each function into data/symbols.txt.

#[allow(unused_imports)]
use recomp::rt::call_original;
use recomp::rt::{Cpu, Hook};
#[allow(unused_imports)]
use recomp::ver::Us;

/// Every hook: (address in the version that runs, function).
pub fn all() -> Vec<(u32, Hook)> {
    use crate::{frames, wide};
    let p = wide::PROJECTIONS;
    let table: &[(Us, Hook)] = &[
        (START_DIALOG, start_dialog),
        (crate::pad::JOY_INIT, crate::pad::joy_init),
        (crate::pad::JOY_READ, crate::pad::joy_read),
        (crate::pad::PLAY_VIDEO, crate::pad::play_video),
        (frames::NOW_MS, frames::clock),
        (frames::TIME_OF_DAY_MS, frames::clock),
        (frames::FRAME_WAIT, frames::frame_wait),
        (frames::WAIT_UNTIL, frames::wait_until),
        (frames::LEVEL_PICTURE, frames::level_picture),
        (frames::MENU_FRAME, frames::menu_frame),
        (frames::DRAW_PLAYERS, frames::draw_players),
        (frames::CAMERA_MOVES[0], frames::camera_place),
        (frames::CAMERA_MOVES[1], frames::camera_look),
        (frames::LOOK_ANGLES, frames::look_angles),
        (frames::PUMP_MESSAGES, frames::pump_messages),
        (frames::PAUSE_WAIT, frames::pause_wait),
        (crate::jump::READ_PAD, crate::jump::read_pad),
        (
            crate::pictures::CAMERA_MATRIX,
            crate::pictures::camera_matrix,
        ),
        (crate::pictures::ROTATION, crate::pictures::rotation),
        (crate::subpixel::DRAW_POLYGON, crate::subpixel::draw_polygon),
        (crate::subpixel::BACKGROUND, crate::subpixel::background),
        (p[0], wide::project0),
        (p[1], wide::project1),
        (p[2], wide::project2),
        (p[3], wide::project3),
        (p[4], wide::project4),
        (p[5], wide::project5),
        (p[6], wide::project6),
        (wide::MAKE_FRUSTUM, wide::make_frustum),
        (wide::WORLD, wide::world),
        (wide::LEVEL_DRAW, wide::level_draw),
        (wide::DRAW_LISTS, wide::draw_lists),
        (wide::HUD, wide::hud),
        (wide::HUD_TEXT, wide::hud_text),
        (wide::HUD_PICTURE, wide::hud_picture),
    ];
    let mut all: Vec<(u32, Hook)> = table.iter().map(|&(a, h)| (a.at(), h)).collect();
    // XANLIB.DLL's, at its own base (not mapped by version)
    all.push((crate::video::DRAW_FRAME, crate::video::draw_frame));
    all
}

/// The start dialog "Pandemonium Direct Draw Configuration" (template 0x3f8): windowed or full
/// screen, saved as UseFullscreen. With Glide the game always draws into our window, so the
/// choice changes nothing: the dialog is left out.
const START_DIALOG: Us = Us(0x4397b0);
/// The dialog's choice (1: full screen), read by the window procedure.
const FULLSCREEN: Us = Us(0x4725d8);

/// What the dialog does on Start with full screen chosen (as the registry's default and every
/// test so far had it), without showing it: 1, the game goes on (0 would be Cancel).
fn start_dialog(c: &mut Cpu) {
    win32::platform::mem().wr8(FULLSCREEN.at(), 1);
    c.r[4] += 4; // the return address (cdecl, no arguments)
    c.r[0] = 1;
}

// Example: the game's frame wait, where debug commands and savestates can run.
//
// const FRAME_WAIT: Us = Us(0x406a30);
//
// fn frame_wait(c: &mut Cpu) {
//     win32::platform::savestate::frame();
//     win32::platform::cheats::run_pending(c);
//     call_original(c, FRAME_WAIT.at());
// }

#[allow(dead_code)]
fn _example(_c: &mut Cpu) {}
