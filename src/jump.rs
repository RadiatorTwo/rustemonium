//! The double jump, judged by what the player saw.
//!
//! In the air a new press of Jump jumps again, but only near the top of the jump: the player's
//! handler (0x428230) wants the speed upwards between `SPEEDS`. Gravity takes 679 a frame, so
//! that is 6 of the game's 30 frames a second, the last of them the second after the top. The
//! original showed each frame at once; our pictures between frames show the game a frame late
//! (`frames.rs`), so a press at what looks like the last moment came a frame too late. Here a
//! press also counts when the frame before, the one on the screen, was still in time. Nothing
//! the original takes is refused.

use crate::frames;
use recomp::rt::{Cpu, ESP, call_original};
use recomp::ver::Us;
use std::ops::Range;
use std::sync::Mutex;
use win32::platform::mem;

/// Reads the pad (keys, joystick, a demo's recording) into `PAD`, the last one into `PAD_LAST`.
/// Called by the player's handler at its start.
pub const READ_PAD: Us = Us(0x42ac30);
/// Where the player's handler goes on after `READ_PAD`.
const HANDLER_RETURN: Us = Us(0x428278);
/// The handler's argument (the player's object), from the stack pointer at `READ_PAD`.
const HANDLER_ARG: u32 = 0x9c;
const PAD: Us = Us(0x470374);
const PAD_LAST: Us = Us(0x470378);
/// Points to the pad bits of the actions: +1 Jump.
const ACTIONS: Us = Us(0x4714f8);
/// The game's state; `DEMO`: the pad is not the player's.
const GAME: Us = Us(0x471c58);
const DEMO: u32 = 0x102;
/// The player's speed upwards.
const SPEED: Us = Us(0x814e88);
/// The player's state, and the bits with which the handler does not come to the double jump
/// (0x800_0000: jumped twice already) or comes to it another way.
const STATE: Us = Us(0x814e70);
const STATE_NO: u32 = 0x8c0f_8854;
/// What the player does; 0 in `ACT_MASK`: nothing special.
const ACT: Us = Us(0x814ff8);
const ACT_MASK: u32 = 0xf_0000;
/// The speeds upwards at which the handler lets a double jump begin (both ends not in it).
const SPEEDS: Range<i32> = -0x3ff..0xc00;

/// The logic frame and the speed at the last `READ_PAD` in the air.
static LAST: Mutex<Option<(u64, i32)>> = Mutex::new(None);

/// The speed the double jump is judged by: the last frame's when that was in time and this
/// one's, falling, no longer is.
fn judged(now: i32, last: Option<i32>) -> i32 {
    match last {
        Some(last) if now < SPEEDS.start && SPEEDS.contains(&last) => last,
        _ => now,
    }
}

pub fn read_pad(c: &mut Cpu) {
    let m = mem();
    let sp = c.r[ESP];
    let handler = m.rd32(sp) == HANDLER_RETURN.at();
    call_original(c, READ_PAD.at());
    let Some(frame) = frames::logic_frame().filter(|_| handler) else {
        return;
    };
    let player = m.rd32(sp + HANDLER_ARG);
    // in the air, and the handler takes the pad
    if m.rd32(player + 0x1c) & 0x400 == 0 || m.rd8(player + 0xd) & 1 != 0 {
        *LAST.lock().unwrap() = None;
        return;
    }
    let now = m.rd32(SPEED.at()) as i32;
    let last = LAST.lock().unwrap().replace((frame, now));
    let last = last.filter(|l| l.0 + 1 == frame).map(|l| l.1);
    let jump = m.rd8(m.rd32(ACTIONS.at()) + 1) as u32;
    let pressed = m.rd32(PAD.at()) & jump != 0 && m.rd32(PAD_LAST.at()) & jump == 0;
    if pressed
        && m.rd32(GAME.at()) & DEMO == 0
        && m.rd32(STATE.at()) & STATE_NO == 0
        && m.rd32(ACT.at()) & ACT_MASK == 0
    {
        // (the double jump sets the speed anew)
        m.wr32(SPEED.at(), judged(now, last) as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the game's own test takes a speed.
    fn taken(v: i32) -> bool {
        v > -0x400 && v < 0xc00
    }

    #[test]
    fn a_frame_longer() {
        // a jump's speeds, 679 less each frame
        let v: Vec<i32> = (0..18).map(|k| 5260 - 679 * k).collect();
        let original: Vec<i32> = v.iter().copied().filter(|&v| taken(v)).collect();
        assert_eq!(original, [2544, 1865, 1186, 507, -172, -851]);
        let ours: Vec<i32> = v
            .windows(2)
            .filter(|w| taken(judged(w[1], Some(w[0]))))
            .map(|w| w[1])
            .collect();
        assert_eq!(ours, [2544, 1865, 1186, 507, -172, -851, -1530]);
    }

    #[test]
    fn nothing_known_before() {
        assert_eq!(judged(-1530, None), -1530);
        // too early stays too early
        assert_eq!(judged(3223, Some(3902)), 3223);
    }
}
