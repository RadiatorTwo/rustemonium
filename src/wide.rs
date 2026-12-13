//! Widescreen (Hor+, recomp_kit GUIDE 8c): a level and the map between levels (both drawn by
//! `LEVEL_DRAW`) take the window's aspect and show more at the left and right; the main menu,
//! the videos and the game's pause stay 4:3.
//!
//! The game projects like the PlayStation's GTE, in software: a point in camera space
//! (x, y, z) goes to the screen (320x240) at sx = 160 + x * H / z, sy = 120 + y * H / z, H the
//! projection's distance (`PROJ_H`, 20.12 fixed, 0xe9555 = 233.3; the camera zooms by changing
//! it). Seven functions project (`PROJECTIONS`), all read H, and they drop a polygon whose
//! corners are all left or right of the screen. The view's four planes, which leave out whole
//! objects, are made from H too (`make_frustum`, the corners (±0x8000, ±0x6000, H / 20)).
//!
//! In a wide level the projections and the planes get H times k = (4/3) / aspect: x and y come
//! out smaller by k, so the 320 columns hold 1 / k times as much and the planes let in as much
//! more. The 3D is drawn over the whole frame's width and 1 / k times its height around the
//! middle, cut to the frame (`View::Tall`): the proportions are right, the height shows what
//! it did at 4:3. The game's own H stays as it was (put back after each projection), so its
//! zoom goes on as before.
//!
//! The level's picture (`LEVEL_DRAW`) draws the background (sky), then the 3D depth lists
//! (`DRAW_LISTS`), both in the tall view, then the HUD (`HUD`) and the messages, unstretched in
//! the frame's 4:3 middle (`View::Hud`). The HUD's hearts and lives (top left) and treasure
//! (top right) go to the frame's edges, larger by the HUD size (registry `HudSize`, percent,
//! 100 by default; also in a 4:3 frame), each element as a whole by its side (`hud_element`);
//! centred text (the level's name, "Press X to switch player") stays in the middle.
//!
//! On by default; the settings menu (F10, page Display) switches widescreen, the HUD at the
//! edges and its size.

use recomp::rt::{Cpu, ESP, call_original};
use recomp::ver::Us;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};
use win32::platform::glide::{self, View};
use win32::platform::setting::Setting;
use win32::platform::{guest_call, mem};

static WIDE: Setting = Setting::new("Widescreen", "WIDE", true);
static HUD_EDGES: Setting = Setting::new("HudEdges", "", true);

/// The settings menu's rows.
pub fn options() -> [win32::platform::options::Row; 3] {
    use win32::platform::options::Row;
    [
        Row::on_off(
            "Widescreen",
            "Levels and the map as wide as the window",
            || WIDE.get(),
            |on| WIDE.set(on),
        ),
        Row::on_off(
            "HUD at the edges",
            "Widescreen: hearts, lives and treasure at the window's edges (off: in the 4:3 middle)",
            || HUD_EDGES.get(),
            |on| HUD_EDGES.set(on),
        ),
        Row::choice(
            "HUD size",
            "Hearts, lives and treasure larger, each from its corner",
            || {
                let cur = HUD_SIZES.iter().position(|&v| v == hud_size()).unwrap_or(0);
                (HUD_SIZES.iter().map(|v| format!("{v}%")).collect(), cur)
            },
            |k| set_hud_size(HUD_SIZES[k]),
        ),
    ]
}

/// The projection's distance H (20.12 fixed).
const PROJ_H: Us = Us(0x47037c);

/// The functions that project polygons with H.
pub const PROJECTIONS: [Us; 7] = [
    Us(0x40ce50),
    Us(0x40d900),
    Us(0x40e3c0),
    Us(0x40ee70),
    Us(0x4108c0),
    Us(0x411250),
    Us(0x411c20),
];

/// Makes the view's planes from H (its argument, cdecl).
pub const MAKE_FRUSTUM: Us = Us(0x434cf0);

/// The level's (or the map's) frame: camera, objects, projection, then the picture
/// (`LEVEL_DRAW`).
pub const WORLD: Us = Us(0x43e710);

/// The level's picture: background, the 3D depth lists, the HUD, the swap (0x453b10).
pub const LEVEL_DRAW: Us = Us(0x440c90);

/// Draws the 3D depth lists (1024 of them, far to near).
pub const DRAW_LISTS: Us = Us(0x449d20);

/// How long after the last level picture the frame stays wide.
const LINGER: Duration = Duration::from_millis(250);

/// When the last level picture was drawn.
static LAST_LEVEL: Mutex<Option<Instant>> = Mutex::new(None);

/// The k the view's planes were last made with (f32 bits).
static FRUSTUM_K: AtomicU32 = AtomicU32::new(0x3f80_0000);

/// The aspect the next frame is drawn with, for a window of aspect `window`.
pub fn aspect(window: Option<f32>) -> f32 {
    let level = LAST_LEVEL
        .lock()
        .unwrap()
        .is_some_and(|t| t.elapsed() < LINGER);
    match window {
        Some(a) if WIDE.get() && level => a.max(4.0 / 3.0),
        _ => 4.0 / 3.0,
    }
}

/// k = (4/3) / the frame's aspect: 1 in a 4:3 frame.
fn k() -> f32 {
    let a = glide::frame_aspect();
    if a > 4.0 / 3.0 + 0.01 {
        (4.0 / 3.0) / a
    } else {
        1.0
    }
}

fn scaled(h: u32, k: f32) -> u32 {
    (h as i32 as f64 * k as f64).round() as i32 as u32
}

/// The H the last projection ran with (times k): the vertices' exact places (`subpixel.rs`).
static PROJECTED_H: AtomicU32 = AtomicU32::new(0);

pub fn projected_h() -> i32 {
    PROJECTED_H.load(Ordering::Relaxed) as i32
}

/// A projection: H times k while it runs.
fn project(c: &mut Cpu, f: Us) {
    let k = k();
    let m = mem();
    let h = m.rd32(PROJ_H.at());
    if k == 1.0 {
        PROJECTED_H.store(h, Ordering::Relaxed);
        return call_original(c, f.at());
    }
    let wide = scaled(h, k);
    PROJECTED_H.store(wide, Ordering::Relaxed);
    m.wr32(PROJ_H.at(), wide);
    call_original(c, f.at());
    m.wr32(PROJ_H.at(), h);
}

macro_rules! projections {
    ($($name:ident = $k:expr),*) => {
        $(pub fn $name(c: &mut Cpu) {
            project(c, PROJECTIONS[$k]);
        })*
    };
}
projections!(
    project0 = 0,
    project1 = 1,
    project2 = 2,
    project3 = 3,
    project4 = 4,
    project5 = 5,
    project6 = 6
);

/// The view's planes, from H times k.
pub fn make_frustum(c: &mut Cpu) {
    let k = k();
    let at = c.r[ESP] + 4;
    let m = mem();
    m.wr32(at, scaled(m.rd32(at), k));
    FRUSTUM_K.store(k.to_bits(), Ordering::Relaxed);
    call_original(c, MAKE_FRUSTUM.at());
}

/// The level's frame: the view's planes made anew when k changed (the frame turned wide or
/// back, or the window's aspect changed).
pub fn world(c: &mut Cpu) {
    if FRUSTUM_K.load(Ordering::Relaxed) != k().to_bits() {
        let regs = c.r;
        let h = mem().rd32(PROJ_H.at());
        guest_call(c, MAKE_FRUSTUM.at(), &[h]);
        c.r = regs;
    }
    crate::frames::level_frame(c);
}

/// The frame being drawn is wide.
fn wide_now() -> bool {
    glide::frame_aspect() > 4.0 / 3.0 + 0.01
}

/// The view the 3D is drawn in: H times k draws everything lower by k as well; the view puts
/// the height back (1 / k = the frame's aspect over 4:3).
fn tall() -> View {
    View::Tall(glide::frame_aspect() / (4.0 / 3.0))
}

/// The level's picture: everything up to the 3D lists over the whole frame, the HUD after them
/// in its 4:3 middle.
pub fn level_draw(c: &mut Cpu) {
    *LAST_LEVEL.lock().unwrap() = Some(Instant::now());
    let wide = wide_now();
    if wide {
        glide::set_view(tall());
    }
    call_original(c, LEVEL_DRAW.at());
    if wide {
        glide::set_view(View::Full);
    }
}

/// The 3D depth lists; the HUD follows in the 4:3 middle.
pub fn draw_lists(c: &mut Cpu) {
    let wide = wide_now();
    if wide {
        glide::set_view(tall());
    }
    call_original(c, DRAW_LISTS.at());
    if wide {
        glide::set_view(View::Hud(0.5));
    }
}

/// The HUD: hearts and lives at the top left, the treasure at the top right (its argument:
/// what 0x425200 gives).
pub const HUD: Us = Us(0x44a720);

/// The HUD's text (x, y, the text, 0 left-aligned at x, 1 centred, 2 right-aligned); it draws
/// each letter with `HUD_PICTURE`.
pub const HUD_TEXT: Us = Us(0x44a540);

/// A picture of the HUD (x, y, the picture, ...): a heart, the ankh, the treasure.
pub const HUD_PICTURE: Us = Us(0x449f40);

/// While the HUD is drawn with its corners placed (`hud`): at the frame's edges, how much
/// larger.
static CORNERS: Mutex<Option<(bool, f32)>> = Mutex::new(None);

/// The HUD: its corners at the frame's edges when it is wide, larger by the HUD size.
pub fn hud(c: &mut Cpu) {
    let edges = HUD_EDGES.get() && wide_now();
    let scale = hud_size() as f32 / 100.0;
    *CORNERS.lock().unwrap() = (edges || scale != 1.0).then_some((edges, scale));
    call_original(c, HUD.at());
    *CORNERS.lock().unwrap() = None;
}

/// Draws the HUD element `f` placed by its x, y (screen pixels, 320x240) at the corner of its
/// side and half: the elements are a row each (hearts, the treasure and its count), which a
/// placement by triangle would tear apart where they cross a third of the screen. Centred
/// text (`centred`) is a message across the screen (the level's name, "Press spacebar to enter
/// level"): drawn as it is in the 4:3 middle.
fn hud_element(c: &mut Cpu, f: Us, centred: bool) {
    let Some((edges, scale)) = CORNERS.lock().unwrap().take() else {
        return call_original(c, f.at());
    };
    let arg = |k| win32::platform::arg(c, k) as i32;
    let (x, y) = (arg(0), arg(1));
    if !centred {
        let cx = if x < 160 { 0.0 } else { 1.0 };
        let cy = if y < 120 { 0.0 } else { 1.0 };
        glide::set_view(View::Scaled {
            at: if edges { cx } else { 0.5 },
            corner: (cx, cy),
            scale,
        });
    }
    // (the text's letters are pictures: they go with their text)
    call_original(c, f.at());
    glide::set_view(View::Hud(0.5));
    *CORNERS.lock().unwrap() = Some((edges, scale));
}

pub fn hud_text(c: &mut Cpu) {
    let centred = win32::platform::arg(c, 3) == 1;
    hud_element(c, HUD_TEXT, centred);
}

pub fn hud_picture(c: &mut Cpu) {
    hud_element(c, HUD_PICTURE, false);
}

/// The HUD sizes offered, in percent.
const HUD_SIZES: [u32; 5] = [100, 125, 150, 175, 200];

/// The HUD's size in percent (registry `HudSize`; 0: not read yet).
static HUD_SIZE: AtomicU32 = AtomicU32::new(0);

fn hud_size() -> u32 {
    let v = HUD_SIZE.load(Ordering::Relaxed);
    if v != 0 {
        return v;
    }
    let v = win32::platform::advapi32::value("", "HudSize")
        .and_then(|(_, d)| Some(u32::from_le_bytes(d.get(..4)?.try_into().ok()?)))
        .filter(|v| HUD_SIZES.contains(v))
        .unwrap_or(100);
    HUD_SIZE.store(v, Ordering::Relaxed);
    v
}

fn set_hud_size(v: u32) {
    HUD_SIZE.store(v, Ordering::Relaxed);
    win32::platform::advapi32::set_value("", "HudSize", 4, &v.to_le_bytes());
}
