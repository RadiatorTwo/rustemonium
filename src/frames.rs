//! More than 30 pictures a second (recomp_kit GUIDE 8b): the game's logic stays at its 30 frames
//! a second, pictures come in between at the display's rate.
//!
//! The game's loop (0x423730) runs a level's (or the map's) frame (`LEVEL_FRAME`), then waits
//! for the next one (`FRAME_WAIT`, 33 ms after the last). A frame's logic and its drawing are
//! mixed: `LEVEL_PICTURE` (the last call of the level's frame) runs each object's behaviour
//! (a function by its type from `HANDLERS`) while it projects the object, moves the camera on
//! (`CAMERA_MOVES`), then draws the picture (`LEVEL_DRAW`) and swaps (`PRESENT`).
//!
//! In the loop the logic frame's own drawing is left out (`glide::set_discard`: the game's
//! state and textures still go to Glide) and the wait is ours (`frame_wait`): the logic frames
//! on a steady 30 Hz grid (`tween::LogicClock`), and until the next one is due, pictures:
//! `LEVEL_PICTURE` again with every behaviour and camera move left out (the tables point to an
//! empty function), no messages pumped (input and the game's pause stay with the logic
//! frames), and everything the picture changed in the game's data and its heap put back
//! afterwards (`tween::Statics`, the heap's bookkeeping with `heap_keep`). Each picture shows
//! the game between its last two logic frames (`pictures.rs`), a frame late.
//!
//! Showing the game a frame late costs the player time to react. The keys that came during the
//! wait therefore reach the logic frame after it (`take_keys`; the game took them a frame
//! later), and the double jump goes by the frame on the screen (`jump.rs`).
//!
//! Pacing: a picture is shown no sooner than the frame limit allows (`frame_limit::pace`), with
//! vsync each at a refresh of the display (`vblank.rs`), at least as long apart as a picture
//! costs, and drawn for that refresh's time (`Pacer::next_shown`); the wait for it is before
//! the picture (`Pacer::next_swap`), with the turn handed to the game's other threads.
//!
//! The demo (a level playing by itself when the main menu waits, 0x45a210) runs level frames
//! the same way, its wait `WAIT_UNTIL`. The main menu (its own loop at 30 frames a second,
//! `MENU_FRAME`, two animated figures) too: its logic frame's drawing is left out, its pictures
//! are `MENU_FRAME` again (its wait none), the figures' places, turns and poses as its logic
//! frames drew them, mixed (`draw_players`, `pictures::menu_place`). The videos stay as they
//! are.

use recomp::rt::{Cpu, EAX, ESP, call_original};
use recomp::ver::Us;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use win32::platform::glide;
use win32::platform::tween::{self, LogicClock, Pacer, Statics};
use win32::platform::{frame_limit, guest_call, hold_turn, input_clock, mem, user32, without_turn};

/// Waits for the next frame: `wait_until(last + 33)` (cdecl: the last frame's time, a pointer
/// the game passes 30 in); returns the game's time (ms).
pub const FRAME_WAIT: Us = Us(0x4236d0);
/// Where the game's loop goes on after `FRAME_WAIT` (its other callers keep their own wait).
const LOOP_WAIT_RETURN: Us = Us(0x4239aa);
/// The game's time (ms): RDTSC, its rate measured at the first call with Sleep(1000).
pub const NOW_MS: Us = Us(0x4372d0);
/// The game's other clock (ms since its first call): the time of day (the C runtime's ftime,
/// GetLocalTime).
pub const TIME_OF_DAY_MS: Us = Us(0x40bbb0);
/// Waits until the game's time reaches the argument (cdecl); returns the game's time.
pub const WAIT_UNTIL: Us = Us(0x437360);
/// Where the demo's loop (0x45a210: a level played by itself for 682 frames, until a key)
/// goes on after `WAIT_UNTIL` (33 or 34 ms after its last frame).
const DEMO_WAIT_RETURN: Us = Us(0x45a280);

/// A level's (or the map's) frame: its logic, then `LEVEL_PICTURE`.
pub const LEVEL_FRAME: Us = Us(0x43e710);
/// Where the game's loop and the demo's go on after `LEVEL_FRAME`.
const LOOP_FRAME_RETURNS: [Us; 2] = [Us(0x42393e), Us(0x45a252)];
/// A level's frame after its logic (cdecl: the level, 0): behaviours, camera, projection,
/// picture.
pub const LEVEL_PICTURE: Us = Us(0x412380);
/// Where `LEVEL_FRAME` goes on after `LEVEL_PICTURE`.
const PICTURE_RETURN: Us = Us(0x43e7fa);
/// The level running (its record).
const LEVEL: Us = Us(0x814264);
/// The behaviours by an object's type (`[object + 0x7d]`, 32) and by its state
/// (`[object + 0x7f]`, 8, before them): 40 function pointers.
const HANDLERS: Us = Us(0x8142e0);
const HANDLERS_N: u32 = 40;
/// An empty function (`ret`): the behaviours in a picture.
const NOOP: Us = Us(0x40bcf0);
/// The camera's moves in `LEVEL_PICTURE` (a step each call): towards a new place
/// (`[view + 0x48]` steps left), towards a new point to look at (`[0x814cc4]` steps left).
pub const CAMERA_MOVES: [Us; 2] = [Us(0x4356c0), Us(0x4358e0)];

/// One round of the window's messages (key_down/key_up, the pause on Escape).
pub const PUMP_MESSAGES: Us = Us(0x436e20);
/// Pumps messages while the game's pause menu is up.
pub const PAUSE_WAIT: Us = Us(0x436f80);

/// The main menu's frame (cdecl: the button chosen, then its two figures, 0x1c bytes each in
/// the loop's frame on the stack; its loop calls it at 0x43f5ac): the background, the
/// figures (0x43fec0 each: their place, turn and the pose of their animation's next step, then
/// `DRAW_PLAYERS`), the buttons (0x440790), then 0x4405e0 (the swap and `FRAME_WAIT`,
/// returning to `MENU_WAIT_RETURN`).
pub const MENU_FRAME: Us = Us(0x43fe60);
/// Where the main menu's loop goes on after `MENU_FRAME`.
const MENU_FRAME_RETURN: Us = Us(0x43f5b1);
/// The main menu's figures: their records' size (`MENU_FRAME`'s second argument, two of them).
const MENU_FIGURES_BYTES: u32 = 2 * 0x1c;
/// Where 0x4405e0 goes on after `FRAME_WAIT` (in `MENU_FRAME`).
const MENU_WAIT_RETURN: Us = Us(0x4405ff);
/// Draws the players' list (the menu's figures too).
pub const DRAW_PLAYERS: Us = Us(0x40c020);

/// The main menu's logic frame runs (its drawing left out: the pictures after it show it).
static MENU: AtomicBool = AtomicBool::new(false);
/// A picture of the main menu is being drawn.
static MENU_PICTURE: AtomicBool = AtomicBool::new(false);
/// `MENU_FRAME`'s arguments in the last logic frame.
static MENU_ARGS: Mutex<[u32; 2]> = Mutex::new([0; 2]);
/// `DRAW_PLAYERS`' calls in this menu frame or picture.
static MENU_CALL: AtomicU32 = AtomicU32::new(0);
/// The menu picture's alpha.
static MENU_ALPHA: Mutex<Option<u32>> = Mutex::new(None);

/// The game's logic rate.
const RATE: u32 = 30;

/// The game's data (.data with its uninitialised part), put back after each picture.
static STATICS: Statics = Statics {
    range: (0x46a000, 0x81b000),
    // what the game believes Glide's colour combine and chroma key to be set to: Glide keeps
    // what the picture set. Put back, the two disagree when the next picture draws other
    // things last (Pandemonium 2: one picture with a black sky when the HUD had slid out)
    left: &[(0x8140d8, 0x8140e0)],
};

static LOGIC: LazyLock<LogicClock> = LazyLock::new(|| LogicClock::new(RATE));
static PACER: Pacer = Pacer::new();
/// When the last logic frame of the loop ran.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);
/// Logic frames since the loop (re)started.
static FRAME: AtomicU64 = AtomicU64::new(0);
/// The level's frame running is the loop's (its picture is drawn again by `frame_wait`).
static LOOP_FRAME: AtomicBool = AtomicBool::new(false);
/// A picture between logic frames is being drawn.
static PICTURE: AtomicBool = AtomicBool::new(false);

/// `--no-pictures`: the game's own 30 pictures a second (to compare).
fn off() -> bool {
    static OFF: LazyLock<bool> = LazyLock::new(|| recomp::config::env_on("NO_PICTURES"));
    *OFF
}

/// `--no-tween`: pictures between logic frames, each of the newest one (to compare).
fn no_tween() -> bool {
    static OFF: LazyLock<bool> = LazyLock::new(|| recomp::config::env_on("NO_TWEEN"));
    *OFF
}

/// The game's loop runs (its last logic frame less than 250 ms ago).
fn in_loop() -> bool {
    LAST.lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
}

/// Where the game is, for the log's speed lines (`Game::place`).
pub fn place() -> &'static str {
    if crate::pad::video_playing() {
        "video"
    } else if MENU_PICTURE.load(Ordering::Relaxed) {
        "main menu"
    } else if in_picture() {
        "level or map"
    } else {
        ""
    }
}

/// A picture between logic frames is being drawn.
pub fn in_picture() -> bool {
    PICTURE.load(Ordering::Relaxed)
}

/// Both clocks of the game: the guest's, which stands still while a menu is open.
///
/// The loading screen (0x415cb0), the map and the level's end (0x4401c0) and the menus take
/// their start from `TIME_OF_DAY_MS` and wait by `NOW_MS` for 33 ms later (`FRAME_WAIT`): as
/// long as the first is ahead of the second. That was a second (`NOW_MS`'s Sleep), more by the
/// error of the rate measured (0.9 ms a second), and all the time spent in the pause and in
/// F10, where only the time of day ran on: 15 s before every level (issue #2).
pub fn clock(c: &mut Cpu) {
    skip(c);
    c.r[EAX] = win32::platform::kernel32::guest_ms();
}

fn return_address(c: &Cpu) -> u32 {
    mem().rd32(c.r[ESP])
}

/// Leave a cdecl function without running it (eax 0).
fn skip(c: &mut Cpu) {
    c.r[ESP] += 4;
    c.r[EAX] = 0;
}

/// The level's frame: from the game's loop, its picture is drawn again after it.
pub fn level_frame(c: &mut Cpu) {
    let ret = return_address(c);
    let ours = !off() && LOOP_FRAME_RETURNS.iter().any(|r| r.at() == ret);
    LOOP_FRAME.store(ours, Ordering::Relaxed);
    call_original(c, LEVEL_FRAME.at());
    LOOP_FRAME.store(false, Ordering::Relaxed);
}

/// The level's frame after its logic: in the loop's frame, its drawing left out (the
/// pictures after it show it).
pub fn level_picture(c: &mut Cpu) {
    let discard = !in_picture()
        && LOOP_FRAME.load(Ordering::Relaxed)
        && return_address(c) == PICTURE_RETURN.at();
    if discard {
        glide::set_discard(true);
    }
    let t = Instant::now();
    call_original(c, LEVEL_PICTURE.at());
    if discard {
        glide::set_discard(false);
    }
    let d = t.elapsed();
    if !in_picture() && d > Duration::from_millis(20) && recomp::config::env("FRAME_LOG").is_some()
    {
        eprintln!(
            "frames {}: the logic frame's drawing took {:.1} ms at {:.0} ms",
            FRAME.load(Ordering::Relaxed),
            d.as_secs_f64() * 1000.0,
            win32::platform::kernel32::start_time()
                .elapsed()
                .as_secs_f64()
                * 1000.0
        );
    }
}

/// The game's frame wait: from its loop and from the main menu's, ours; in a menu picture none.
pub fn frame_wait(c: &mut Cpu) {
    let ret = return_address(c);
    if MENU_PICTURE.load(Ordering::Relaxed) && ret == MENU_WAIT_RETURN.at() {
        let now = guest_call(c, NOW_MS.at(), &[]);
        skip(c);
        c.r[EAX] = now;
        return;
    }
    if !off() && ret == LOOP_WAIT_RETURN.at() {
        return wait(c, Loop::Level);
    }
    if !off() && ret == MENU_WAIT_RETURN.at() && MENU.load(Ordering::Relaxed) {
        // the menu's own drawing was left out up to here
        glide::set_discard(false);
        return wait(c, Loop::Menu);
    }
    call_original(c, FRAME_WAIT.at());
}

/// The game's wait for a time: from the demo's loop, ours.
pub fn wait_until(c: &mut Cpu) {
    if off() || return_address(c) != DEMO_WAIT_RETURN.at() {
        return call_original(c, WAIT_UNTIL.at());
    }
    wait(c, Loop::Level);
}

/// The main menu's frame: from its loop, its drawing left out (the pictures in its wait show
/// it).
pub fn menu_frame(c: &mut Cpu) {
    if off() || in_picture() || return_address(c) != MENU_FRAME_RETURN.at() {
        return call_original(c, MENU_FRAME.at());
    }
    let m = mem();
    let sp = c.r[ESP];
    *MENU_ARGS.lock().unwrap() = std::array::from_fn(|k| m.rd32(sp + 4 + 4 * k as u32));
    MENU_CALL.store(0, Ordering::Relaxed);
    MENU.store(true, Ordering::Relaxed);
    glide::set_discard(true);
    call_original(c, MENU_FRAME.at());
    glide::set_discard(false);
    MENU.store(false, Ordering::Relaxed);
}

/// The players drawn: in the main menu's logic frame their places noted, in its pictures put
/// between the last two frames; in a level's picture those on path objects (moving platforms)
/// put between the frames in the level, now that the picture's tree has written the objects'
/// matrix records.
pub fn draw_players(c: &mut Cpu) {
    if MENU.load(Ordering::Relaxed) && !in_picture() {
        let call = MENU_CALL.fetch_add(1, Ordering::Relaxed);
        crate::pictures::menu_noted(FRAME.load(Ordering::Relaxed), call);
    } else if MENU_PICTURE.load(Ordering::Relaxed) {
        let call = MENU_CALL.fetch_add(1, Ordering::Relaxed);
        crate::pictures::menu_place(call, *MENU_ALPHA.lock().unwrap());
    } else {
        // (after the level's tree: the matrix records are this picture's)
        if in_picture() {
            crate::pictures::place_riders();
        }
        if logging() {
            *RIDER.lock().unwrap() = crate::pictures::sample_rider();
        }
    }
    call_original(c, DRAW_PLAYERS.at());
}

/// Which loop waits.
#[derive(Clone, Copy, PartialEq)]
enum Loop {
    /// the game's (a level, the map) or the demo's
    Level,
    /// the main menu's
    Menu,
}

/// The wait after a logic frame (cdecl; returns the game's time): pictures until the next
/// one is due.
fn wait(c: &mut Cpu, kind: Loop) {
    let gap = LAST
        .lock()
        .unwrap()
        .is_none_or(|t| t.elapsed() >= Duration::from_millis(250));
    if gap {
        // (re)entering the loop: a new grid, nothing to interpolate from
        LOGIC.reset();
        crate::pictures::forget();
        crate::pictures::menu_forget();
        FRAME.store(0, Ordering::Relaxed);
    }
    let f = FRAME.load(Ordering::Relaxed);
    // the logic frame's time: since the last wait
    let logic = LAST.lock().unwrap().map_or(Duration::ZERO, |t| t.elapsed());
    if kind == Loop::Level {
        crate::pictures::noted(f);
        if logging() {
            let rider = RIDER.lock().unwrap().clone();
            logic_log(f, &format!("{rider} | {}", crate::pictures::paths_noted()));
        }
    }
    let mut pictures = 0u32;
    let mut drawing = Duration::ZERO;
    let mut one = |c: &mut Cpu| {
        // the wait for the picture's turn mostly before it, with the turn handed over: inside
        // the picture the turn is held (`hold_turn`), and the game's other threads (its timer)
        // waited through all pictures and ran late in the logic frame (40 ms ones)
        // (also without a wait, unlimited: the threads waiting for the turn go first)
        let start = PACER.next_swap().checked_sub(lead());
        without_turn(|| {
            if let Some(start) = start {
                tween::sleep_until(start)
            }
        });
        let t = Instant::now();
        let paced = PACED.load(Ordering::Relaxed);
        match kind {
            Loop::Level => picture(c),
            Loop::Menu => menu_picture(c),
        }
        let d = t.elapsed();
        drawing += d;
        pictures += 1;
        // without the wait for the turn
        let cost = (d.as_nanos() as u64).saturating_sub(PACED.load(Ordering::Relaxed) - paced);
        PICTURE_COST.store(
            mean_cost(PICTURE_COST.load(Ordering::Relaxed), cost),
            Ordering::Relaxed,
        );
    };
    // a frame whose pictures would all come after the next one is due still shows one
    let late = LOGIC
        .newest()
        .is_none_or(|(due, _)| PACER.next_shown() >= due + LOGIC.frame_time());
    if late {
        one(c);
    }
    // (a picture is drawn, then swapped: not `swaps_first`)
    LOGIC.frame(|| one(c), &PACER, period(), false);
    *LAST.lock().unwrap() = Some(Instant::now());
    input_clock::logic_frame(LOGIC.frame_time());
    if kind == Loop::Level {
        take_keys(c);
    }
    FRAME.store(f + 1, Ordering::Relaxed);
    log(f + 1, pictures, drawing, logic);
    let now = guest_call(c, NOW_MS.at(), &[]);
    skip(c);
    c.r[EAX] = now;
}

/// A picture between logic frames: the level's frame without its behaviours, everything it
/// changed put back.
fn picture(c: &mut Cpu) {
    let m = mem();
    let level = m.rd32(LEVEL.at());
    if level == 0 {
        return;
    }
    let t0 = Instant::now();
    // (a level is loaded by a thread of its own while the map is drawn)
    let _memory = win32::platform::hold_memory();
    let regs = tween::save(c);
    let heap = Statics {
        range: win32::platform::heap_range(),
        left: &[],
    };
    let saved = (STATICS.save(), heap.save());
    let t1 = Instant::now();
    win32::platform::heap_keep(true);
    for k in 0..HANDLERS_N {
        let a = HANDLERS.at() + 4 * k;
        if m.rd32(a) != 0 {
            m.wr32(a, NOOP.at());
        }
    }
    let shown = PACER.next_shown();
    let alpha = if no_tween() { None } else { LOGIC.alpha(shown) };
    crate::pictures::place(alpha);
    let placed = logging().then(crate::pictures::sample);
    PICTURE.store(true, Ordering::Relaxed);
    hold_turn(true);
    guest_call(c, LEVEL_PICTURE.at(), &[level, 0]);
    hold_turn(false);
    PICTURE.store(false, Ordering::Relaxed);
    if let Some(placed) = placed {
        let rider = RIDER.lock().unwrap().clone();
        let paths = crate::pictures::paths_drawn();
        picture_log(shown, alpha, &format!("{placed} | {rider} | {paths} |"));
    }
    // blocks the picture took or gave back (Glide opened again after the game's pause): as
    // they were
    if win32::platform::heap_keep(false) && recomp::config::env("FRAME_LOG").is_some() {
        eprintln!("frames: a picture changed the heap's blocks (put back)");
    }
    let t2 = Instant::now();
    STATICS.restore(saved.0);
    heap.restore(saved.1);
    tween::restore(c, &regs);
    let ns = |d: Duration| d.as_nanos() as u64;
    KEEPING.fetch_add(ns(t1 - t0) + ns(t2.elapsed()), Ordering::Relaxed);
}

/// A picture of the main menu between logic frames: its frame again with the last one's
/// arguments (the swap in it, its wait none), the figures between the last two frames
/// (`draw_players`), everything it changed put back.
fn menu_picture(c: &mut Cpu) {
    let m = mem();
    let args = *MENU_ARGS.lock().unwrap();
    let t0 = Instant::now();
    // (a level is loaded by a thread of its own while the map is drawn)
    let _memory = win32::platform::hold_memory();
    let regs = tween::save(c);
    let heap = Statics {
        range: win32::platform::heap_range(),
        left: &[],
    };
    let saved = (STATICS.save(), heap.save());
    // the figures' records lie in the loop's frame on the stack
    let figures: Vec<u32> = (0..MENU_FIGURES_BYTES / 4)
        .map(|k| m.rd32(args[1] + 4 * k))
        .collect();
    let t1 = Instant::now();
    win32::platform::heap_keep(true);
    let shown = PACER.next_shown();
    let alpha = if no_tween() { None } else { LOGIC.alpha(shown) };
    *MENU_ALPHA.lock().unwrap() = alpha;
    MENU_CALL.store(0, Ordering::Relaxed);
    PICTURE.store(true, Ordering::Relaxed);
    MENU_PICTURE.store(true, Ordering::Relaxed);
    hold_turn(true);
    guest_call(c, MENU_FRAME.at(), &args);
    hold_turn(false);
    MENU_PICTURE.store(false, Ordering::Relaxed);
    PICTURE.store(false, Ordering::Relaxed);
    if logging() {
        picture_log(shown, alpha, "menu");
    }
    if win32::platform::heap_keep(false) && recomp::config::env("FRAME_LOG").is_some() {
        eprintln!("frames: a menu picture changed the heap's blocks (put back)");
    }
    let t2 = Instant::now();
    STATICS.restore(saved.0);
    heap.restore(saved.1);
    for (k, v) in figures.iter().enumerate() {
        m.wr32(args[1] + 4 * k as u32, *v);
    }
    tween::restore(c, &regs);
    let ns = |d: Duration| d.as_nanos() as u64;
    KEEPING.fetch_add(ns(t1 - t0) + ns(t2.elapsed()), Ordering::Relaxed);
}

/// Time (ns) spent saving and putting back the game's memory around pictures (`--frame-log`).
static KEEPING: AtomicU64 = AtomicU64::new(0);

/// The camera's angles from the point it looks at (`[view + 0x2a]` turn, `[view + 0x28]`
/// tilt, whole 1/4096 turns), after its moves in `LEVEL_PICTURE`.
pub const LOOK_ANGLES: Us = Us(0x433ac0);

/// The camera's angles: not in a picture. They are mixed between the logic frames with their
/// fractions (`pictures::place`); worked out again from the mixed places they came out a
/// little different from the mixed ones whose fractions the matrix gets: the picture shook by
/// up to an angle's unit.
pub fn look_angles(c: &mut Cpu) {
    // (the menu's figures each set their own view: worked out in its pictures too)
    if in_picture() && !MENU_PICTURE.load(Ordering::Relaxed) {
        return skip(c);
    }
    call_original(c, LOOK_ANGLES.at());
}

/// The camera's moves: not in a picture.
fn camera_move(c: &mut Cpu, f: Us) {
    if in_picture() {
        return skip(c);
    }
    call_original(c, f.at());
}

pub fn camera_place(c: &mut Cpu) {
    camera_move(c, CAMERA_MOVES[0]);
}

pub fn camera_look(c: &mut Cpu) {
    camera_move(c, CAMERA_MOVES[1]);
}

/// The keys that came since the last logic frame, before the next one reads them. The game takes
/// one message a frame, in `PRESENT`, after its logic: a key pressed worked a frame later, one
/// behind another key's messages (WM_KEYDOWN, WM_CHAR, WM_KEYUP) up to three more.
fn take_keys(c: &mut Cpu) {
    user32::keys_frame();
    while user32::key_due() {
        guest_call(c, PUMP_MESSAGES.at(), &[]);
    }
}

/// The logic frame running in the loop (None: another loop, or `--no-pictures`).
pub fn logic_frame() -> Option<u64> {
    (LOOP_FRAME.load(Ordering::Relaxed) && !in_picture()).then(|| FRAME.load(Ordering::Relaxed))
}

/// Messages: not in a picture (they reach the game at its logic frames, as before).
pub fn pump_messages(c: &mut Cpu) {
    if in_picture() || LOOP_FRAME.load(Ordering::Relaxed) && user32::key_held_back() {
        return skip(c);
    }
    call_original(c, PUMP_MESSAGES.at());
}

pub fn pause_wait(c: &mut Cpu) {
    if in_picture() {
        return skip(c);
    }
    call_original(c, PAUSE_WAIT.at());
}

/// What a picture takes to draw (ns, a running mean), its wait for its turn left out.
static PICTURE_COST: AtomicU64 = AtomicU64::new(0);
/// The pictures' mean cost (ns) after one of `cost`: an eighth of each new one. A picture far
/// above the mean is an outlier (the first after loading, one that uploads a level's textures)
/// and counts as twice the mean: the pace is set by the cost, and after each the next pictures
/// came 63, 40 and 36 ms apart. A lasting change is followed within some 20 pictures.
fn mean_cost(mean: u64, cost: u64) -> u64 {
    /// the first picture's, at most
    const FIRST: u64 = 4_000_000;
    if mean == 0 {
        cost.min(FIRST)
    } else {
        mean - mean / 8 + cost.min(2 * mean) / 8
    }
}

/// Time (ns) waited for the swaps' turns (`before_shown`).
static PACED: AtomicU64 = AtomicU64::new(0);

/// How long before its turn a picture is begun: a little more than it takes.
fn lead() -> Duration {
    Duration::from_nanos(PICTURE_COST.load(Ordering::Relaxed)).mul_f64(1.25)
}

/// The shortest time between two pictures the computer keeps to with vsync: `lead`. On a display
/// faster than that a picture every refresh came out as one now every refresh, now every second (480 Hz, pictures of 2.3 ms): with vsync the pictures now come
/// every n refreshes, steadily (GUIDE 8b, point 14).
fn shortest() -> Duration {
    // (without vsync there are no refreshes to keep to: kept to it there, a fifth of the pictures
    // the computer can draw were waited away)
    if frame_limit::vsync() {
        lead()
    } else {
        Duration::ZERO
    }
}

/// The time between two pictures the settings ask for (zero: unlimited).
fn period() -> Duration {
    frame_limit::period(shortest())
}

/// At each buffer swap: the pictures' pace (vsync and the frame limit of the settings menu).
pub fn before_shown() {
    // (only in the loop: menus and videos keep the settings' pace)
    let shortest = if in_loop() {
        shortest()
    } else {
        Duration::ZERO
    };
    let t = Instant::now();
    without_turn(|| frame_limit::pace(&PACER, shortest));
    PACED.fetch_add(t.elapsed().as_nanos() as u64, Ordering::Relaxed);
}

/// `--places-log=file` (`--picture-log` is the framework's, `picture_log.rs`): for each picture
/// the time it is shown (ms since the start), the logic frame, alpha, the places
/// set for it (`pictures::sample`) and those the renderer used (`pictures::sample_drawn`):
/// uneven steps are a stutter.
static PLACES_LOG: LazyLock<Option<Mutex<std::fs::File>>> = LazyLock::new(|| {
    let path = recomp::config::env("PLACES_LOG")?;
    std::fs::File::create(path).ok().map(Mutex::new)
});

fn logging() -> bool {
    PLACES_LOG.is_some()
}

/// For the places log: the player in control as `draw_players` last found it
/// (`pictures::sample_rider`), in a logic frame or in a picture.
static RIDER: Mutex<String> = Mutex::new(String::new());

/// A logic frame's line of the places log: "logic", the frame, then what it left.
fn logic_log(frame: u64, text: &str) {
    use std::io::Write;
    if let Some(f) = PLACES_LOG.as_ref() {
        let _ = writeln!(f.lock().unwrap(), "logic {frame} {text}");
    }
}

fn picture_log(shown: Instant, alpha: Option<u32>, placed: &str) {
    use std::io::Write;
    let Some(f) = PLACES_LOG.as_ref() else {
        return;
    };
    // (`shown` as the picture was drawn for it: after its swap the pacer has the next one's)
    let shown = shown.saturating_duration_since(win32::platform::kernel32::start_time());
    let _ = writeln!(
        f.lock().unwrap(),
        "{:.3} {} {} {} {}",
        shown.as_secs_f64() * 1000.0,
        FRAME.load(Ordering::Relaxed),
        alpha.map_or(-1, |a| a as i64),
        placed,
        crate::pictures::sample_drawn()
    );
}

/// `--frame-log`: every 300 logic frames the pictures a logic frame, the time a picture takes
/// and the time a logic frame takes (its own drawing left out, the rest of the loop in).
fn log(frame: u64, pictures: u32, drawing: Duration, logic: Duration) {
    static ON: LazyLock<bool> = LazyLock::new(|| recomp::config::env("FRAME_LOG").is_some());
    // (logic frames counted here: `frame` starts again at 0 after each gap)
    static SUM: Mutex<(u64, Duration, Duration, Duration, u64)> =
        Mutex::new((0, Duration::ZERO, Duration::ZERO, Duration::ZERO, 0));
    if !*ON {
        return;
    }
    if logic > Duration::from_millis(40) && frame > 1 {
        eprintln!(
            "frames {frame}: a logic frame of {:.1} ms at {:.0} ms",
            logic.as_secs_f64() * 1000.0,
            win32::platform::kernel32::start_time()
                .elapsed()
                .as_secs_f64()
                * 1000.0
        );
    }
    if frame == 0 {
        // the first frame after a gap: its time is the gap's
        return;
    }
    let mut s = SUM.lock().unwrap();
    s.0 += pictures as u64;
    s.1 += drawing;
    s.2 += logic;
    s.3 = s.3.max(logic);
    s.4 += 1;
    if s.4 == 300 {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        eprintln!(
            "frames {frame}: {:.2} pictures a logic frame ({:.1} objects followed, {:.1} \
             moved between frames), a picture {:.2} ms ({:.2} of it keeping memory), a logic \
             frame {:.2} ms (longest {:.2})",
            s.0 as f64 / 300.0,
            crate::pictures::NOTED_N.swap(0, Ordering::Relaxed) as f64 / s.0.max(1) as f64,
            crate::pictures::MIXED.swap(0, Ordering::Relaxed) as f64 / s.0.max(1) as f64,
            ms(s.1) / s.0.max(1) as f64,
            KEEPING.swap(0, Ordering::Relaxed) as f64 / 1e6 / s.0.max(1) as f64,
            ms(s.2) / 300.0,
            ms(s.3)
        );
        let [fine, whole, other] = crate::subpixel::drawn();
        eprintln!(
            "frames {frame}: vertices of the depth lists at their exact place {fine}, whole {whole}, others {other}"
        );
        for line in crate::pictures::turns_report() {
            eprintln!("frames {frame}: turns of {line}");
        }
        *s = (0, Duration::ZERO, Duration::ZERO, Duration::ZERO, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::mean_cost;

    #[test]
    fn an_outlier_does_not_set_the_pace() {
        // the first after loading took 4 s
        assert_eq!(mean_cost(0, 4_000_000_000), 4_000_000);
        // one later: the mean of 2 ms hardly moves
        assert!(mean_cost(2_000_000, 4_000_000_000) < 2_300_000);
        // lasting: followed
        let mean = (0..20).fold(2_000_000, |m, _| mean_cost(m, 8_000_000));
        assert!((6_500_000..=8_000_000).contains(&mean), "{mean}");
    }
}
