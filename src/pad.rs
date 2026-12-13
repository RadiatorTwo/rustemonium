//! The gamepad, through the game's own joystick.
//!
//! The game reads one winmm joystick (joyGetPosEx, 0x441c50): X and Y beyond half way are the
//! four directions, buttons 1..4 go through its joystick table (0x4721a0, set in Options >
//! Joystick, saved as JoyControls) to the actions Fire, Jump, Special and Switch player. Its
//! menus take any of the four buttons as Enter. The framework gives it the pads as joystick 0
//! (`win32::Game::pads_as_one`: every pad works it, there is no second player).
//!
//! What is added:
//! - the D-pad moves as the left stick does (the game reads no point-of-view hat);
//! - the actions are bound to pad controls on the settings menu's Gamepad page (F10): A jumps,
//!   X fires, B is Special, Y switches the player. A bound control presses the joystick button
//!   the game's table has for that action, so the game's own joystick options stay as they are;
//! - a pad connected after the start works (the game looked for a joystick once, at its start).
//!
//! Start is Escape (the game's pause), the framework's default.

use recomp::rt::{Cpu, EAX, ESP, call_original};
use recomp::ver::Us;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use win32::platform::options::{Bound, Row};
use win32::platform::{advapi32, dinput, mem};

/// Looks for joystick 0 and calibrates it (at the game's start): `JOY_FOUND` 1 when found.
pub const JOY_INIT: Us = Us(0x441d50);
/// Reads joystick 0 (no arguments): its directions and buttons as a mask in al (buttons 1..4
/// bits 0..3, up 0x10, down 0x20, left 0x40, right 0x80), the buttons also in `JOY_BUTTONS`.
pub const JOY_READ: Us = Us(0x441c50);

/// 1 when the game reads the joystick (byte)
const JOY_FOUND: Us = Us(0x814238);
/// the buttons held at the last read (1..4 as bits 0..3)
const JOY_BUTTONS: Us = Us(0x81423c);
/// how far from the centre a direction counts
const JOY_DEAD: Us = Us(0x814240);
/// the centre of Y and of X
const JOY_CENTRE: [Us; 2] = [Us(0x814250), Us(0x814254)];
/// Plays a video (the intros, the outros; cdecl, its file's name...): any key down stops it
/// (the window procedure sets `[0x816188]`).
pub const PLAY_VIDEO: Us = Us(0x43b150);

/// The joystick table: 8 entries of 8 bytes, +1 the joystick's bit (buttons 1..4: 1, 2, 4, 8),
/// +4 the game's pad bits it gives.
const JOY_TABLE: Us = Us(0x4721a0);

/// The game's pad bits of the actions (the keyboard's table 0x472140 gives the same).
const FIRE: u32 = 0x10;
const SWITCH: u32 = 0x20;
const JUMP: u32 = 0x40;
const SPECIAL: u32 = 0x80;

/// Our pad controls (`dinput::CONTROLS`).
const B: u32 = 2;
const A: u32 = 3;
const X: u32 = 4;
const Y: u32 = 5;
const UP: u32 = 11;
const DOWN: u32 = 12;
const LEFT: u32 = 13;
const RIGHT: u32 = 14;
/// The last control a binding can take (RT, LT, the face buttons, shoulders, Back, the stick
/// clicks and the D-pad).
const LAST: u32 = 14;
/// winmm's buttons 1..4 as our controls (the framework's order: A B X Y)
const WINMM: [u32; 4] = [A, B, X, Y];

/// One binding of the Gamepad page: the row's name, the registry value, the action's pad bit,
/// its controls by default (bit n: our control n).
struct Bind {
    name: &'static str,
    value: &'static str,
    action: u32,
    default: u32,
}

const BINDS: [Bind; 4] = [
    Bind {
        name: "Jump",
        value: "PadJump",
        action: JUMP,
        default: 1 << A,
    },
    Bind {
        name: "Fire",
        value: "PadFire",
        action: FIRE,
        default: 1 << X,
    },
    Bind {
        name: "Special",
        value: "PadSpecial",
        action: SPECIAL,
        default: 1 << B,
    },
    Bind {
        name: "Switch player",
        value: "PadSwitch",
        action: SWITCH,
        default: 1 << Y,
    },
];

/// Each binding's controls (`u32::MAX`: not read from the registry yet).
static BOUND: [AtomicU32; BINDS.len()] = [const { AtomicU32::new(u32::MAX) }; BINDS.len()];

fn bound(k: usize) -> u32 {
    let v = BOUND[k].load(Ordering::Relaxed);
    if v != u32::MAX {
        return v;
    }
    let v = advapi32::value("", BINDS[k].value)
        .and_then(|(_, d)| Some(u32::from_le_bytes(d.get(..4)?.try_into().ok()?)))
        .unwrap_or(BINDS[k].default);
    BOUND[k].store(v, Ordering::Relaxed);
    v
}

fn set_bound(k: usize, v: u32) {
    BOUND[k].store(v, Ordering::Relaxed);
    advapi32::set_value("", BINDS[k].value, 4, &v.to_le_bytes());
}

/// The settings menu's Gamepad page: a row per action (Enter, then a pad control: added;
/// Delete: none).
pub fn options() -> Vec<Row> {
    (0..BINDS.len())
        .map(|k| {
            Row::bind(
                BINDS[k].name,
                "Enter, then a pad button to add it; Delete clears",
                move || {
                    let v = bound(k);
                    let names: Vec<_> = (0..=LAST)
                        .filter(|&c| v >> c & 1 != 0)
                        .map(|c| dinput::CONTROLS[c as usize])
                        .collect();
                    if names.is_empty() {
                        "-".into()
                    } else {
                        names.join(", ")
                    }
                },
                move |b| {
                    // pad controls only: the keys are the game's own options
                    if let Bound::Pad(c) = b
                        && c <= LAST
                    {
                        set_bound(k, bound(k) | 1 << c);
                    }
                },
                move || set_bound(k, 0),
            )
        })
        .collect()
}

/// The joystick button (0..3) the game's table has for an action, if one.
fn table_button(action: u32) -> Option<usize> {
    let m = mem();
    (0..8)
        .map(|i| JOY_TABLE.at() + 8 * i)
        .find(|&e| m.rd32(e + 4) == action && matches!(m.rd8(e + 1), 1 | 2 | 4 | 8))
        .map(|e| m.rd8(e + 1).trailing_zeros() as usize)
}

/// The buttons joystick 0 reports (`win32::Game::pad_buttons`): for each action whose bound
/// controls are held, the button the game's table has for it.
pub fn pad_buttons(held: u32) -> u32 {
    BINDS
        .iter()
        .enumerate()
        .filter(|&(k, _)| held & bound(k) != 0)
        .filter_map(|(_, b)| table_button(b.action))
        .fold(0, |out, i| out | 1 << WINMM[i])
}

/// The axes joystick 0 reports (`win32::Game::joystick_axes`): the left stick, or the D-pad
/// when it is held.
pub fn joystick_axes(p: &dinput::Pad) -> [f32; 6] {
    let mut axes = dinput::joystick_axes(p);
    let b = p.buttons();
    let dpad = |minus: u32, plus: u32| (b >> plus & 1) as f32 - (b >> minus & 1) as f32;
    for (axis, d) in [(0, dpad(LEFT, RIGHT)), (1, dpad(UP, DOWN))] {
        if d != 0.0 {
            axes[axis] = d;
        }
    }
    axes
}

/// The game's joystick set up whether or not a pad is connected now (the framework's axes:
/// 0..65535, a direction from half way, as the game works it out), so a pad connected later
/// works.
pub fn joy_init(c: &mut Cpu) {
    call_original(c, JOY_INIT.at());
    let m = mem();
    if m.rd8(JOY_FOUND.at()) == 0 {
        for at in JOY_CENTRE {
            m.wr32(at.at(), 0x7fff);
        }
        m.wr32(JOY_DEAD.at(), 0x3fff);
        m.wr8(JOY_FOUND.at(), 1);
    }
}

/// A video plays (`PLAY_VIDEO`).
static VIDEO: AtomicBool = AtomicBool::new(false);

/// Whether a video plays (`win32::Game::video_playing`: the pad's A is Space then, which
/// stops it as any key does).
pub fn video_playing() -> bool {
    VIDEO.load(Ordering::Relaxed)
}

pub fn play_video(c: &mut Cpu) {
    VIDEO.store(true, Ordering::Relaxed);
    call_original(c, PLAY_VIDEO.at());
    VIDEO.store(false, Ordering::Relaxed);
}

/// Without a pad the joystick is at rest (the game would print "Joystick read error" at every
/// read).
pub fn joy_read(c: &mut Cpu) {
    if dinput::player_pad(0).is_some() {
        return call_original(c, JOY_READ.at());
    }
    mem().wr32(JOY_BUTTONS.at(), 0);
    c.r[EAX] = 0;
    c.r[ESP] += 4;
}
