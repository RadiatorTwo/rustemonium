//! Polygons without the wobble (recomp_kit `GlideExt::vertex`). The game projects like the
//! PlayStation's GTE, to whole pixels of 320x240 (`wide.rs`): every vertex jumps from pixel to
//! pixel as the camera or an object moves, and at 1280x960 a pixel is four. The polygons
//! wobbled, and a picture between logic frames moved them by whole pixels or not at all.
//!
//! A projected vertex keeps its place in camera space next to its pixels (a record: sx, sy as
//! i16 at +0, +2, then x, y, z times 32 at +4, +8, +0xc), and a polygon of a depth list points
//! to its corners' records (+8, +0xc, +0x10, +0x14). The Glide drawer (`DRAW_POLYGON`) gives
//! Glide x = 2 sx, y = 2 (sy - the view's top), whole. For the polygon it draws, each corner's
//! exact place (sx = 160 + x H / z, as the projection computes it, without the rounding) is
//! noted, and a vertex Glide gets at a corner's whole pixels is drawn at its exact place.
//! Corners nearer than H / 64 (the projection gives them a factor of its own) keep theirs.

use recomp::rt::{Cpu, ESP, call_original};
use recomp::ver::Us;
use std::cell::Cell;
use win32::platform::glide;
use win32::platform::mem;
use win32::platform::setting::Setting;

/// Draws one polygon of a depth list with Glide (cdecl: the polygon).
pub const DRAW_POLYGON: Us = Us(0x44bff0);
/// Points to the view's size: its height (i16) at +4; the drawer puts the 3D (240 high) in its
/// middle.
const VIEW_SIZE: Us = Us(0x4701f4);

/// Where the drawer keeps the GrVertex of each corner, below its stack pointer at the call.
const VERTICES: [u32; 4] = [0x10c, 0x58, 0xd0, 0x94];
/// In the polygon's flags (+6): mirrored, 0x449d70 hands the drawer corners 1, 0, 3, 2.
const MIRRORED: u16 = 4;

/// The address of the GrVertex the drawer makes of the polygon's corner `k`.
fn vertex_of(esp: u32, flags: u16, k: usize) -> u32 {
    let k = if flags & MIRRORED != 0 { k ^ 1 } else { k };
    esp.wrapping_sub(VERTICES[k])
}

/// A corner of the polygon being drawn: its GrVertex's address, Glide's x and y for it (whole)
/// and its exact place. The address tells the corners apart: small polygons (the figures'
/// shoes, the jester's cap) have corners at the same whole pixel, and both at the exact place
/// of one of them left a gap to the next polygon.
#[derive(Clone, Copy, Default)]
struct Corner {
    v: u32,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
}

// (of the thread drawing, the game's: a lock at each of ~2.5 million vertices a second cost)
thread_local! {
    /// the corners of the polygon being drawn, and how many
    static CORNERS: Cell<([Corner; 4], usize)> = const {
        Cell::new(([Corner { v: 0, x: 0.0, y: 0.0, dx: 0.0, dy: 0.0 }; 4], 0))
    };
    /// how far the background's tiles are moved for the picture being drawn (Glide's units)
    static BACKGROUND_SHIFT: Cell<Option<(f32, f32)>> = const { Cell::new(None) };
    /// vertices drawn at their exact place, not, and outside the depth lists and the background
    static DRAWN: Cell<[u64; 3]> = const { Cell::new([0; 3]) };
}

/// For `--frame-log`, since the last call: vertices of the depth lists at their exact place,
/// those that were not, and all others.
pub fn drawn() -> [u64; 3] {
    DRAWN.take()
}

fn count(k: usize) {
    let mut n = DRAWN.get();
    n[k] += 1;
    DRAWN.set(n);
}

/// Vertices at their exact place (off: the original's whole pixels); F10, Display.
pub static SUBPIXEL: Setting = Setting::new("SubpixelGeometry", "SUBPIXEL", true);

/// The settings menu's row.
pub fn option() -> win32::platform::options::Row {
    win32::platform::options::Row::on_off(
        "Sub-pixel geometry",
        "Polygons at their exact place. Off: the original's whole pixels (they wobble)",
        || SUBPIXEL.get(),
        |on| SUBPIXEL.set(on),
    )
}

/// A corner's exact place on the 320x240 screen, from its record (None: not as projected).
fn exact(r: u32, h: i32) -> Option<(f64, f64, i32, i32)> {
    let m = mem();
    let (sx, sy) = (m.rd16(r) as i16 as i32, m.rd16(r + 2) as i16 as i32);
    let d = |a: u32| m.rd32(r + a) as i32 as f64;
    let (x, y, z) = (d(4), d(8), d(0xc));
    if h <= 0 || z <= (h >> 6) as f64 {
        return None;
    }
    let f = h as f64 / 4096.0 / z;
    let (ex, ey) = (160.0 + x * f, 120.0 + y * f);
    // the game rounds down (and its factor too): the exact place lies just above
    let fits = |e: f64, s: i32| (-0.5..1.5).contains(&(e - s as f64));
    (fits(ex, sx) && fits(ey, sy)).then_some((ex, ey, sx, sy))
}

/// The drawer: the polygon's corners noted while it runs.
pub fn draw_polygon(c: &mut Cpu) {
    let m = mem();
    let poly = m.rd32(c.r[ESP] + 4);
    let flags = m.rd16(poly + 6);
    let h = crate::wide::projected_h();
    let top = (0xf0 - m.rd16(m.rd32(VIEW_SIZE.at()) + 4) as i32) >> 1;
    {
        let (mut corners, mut n) = ([Corner::default(); 4], 0);
        for k in 0..if SUBPIXEL.get() { 4 } else { 0 } {
            let r = m.rd32(poly + 8 + 4 * k);
            if r < 0x10000 {
                continue;
            }
            if let Some((ex, ey, sx, sy)) = exact(r, h) {
                corners[n] = Corner {
                    v: vertex_of(c.r[ESP], flags, k as usize),
                    x: (2 * sx) as f32,
                    y: (2 * (sy - top)) as f32,
                    dx: (2.0 * (ex - sx as f64)) as f32,
                    dy: (2.0 * (ey - sy as f64)) as f32,
                };
                n += 1;
            }
        }
        CORNERS.set((corners, n));
    }
    call_original(c, DRAW_POLYGON.at());
    CORNERS.set(Default::default());
}

/// The level's background (sky and far scenery, tiles scrolled by the camera's angles).
pub const BACKGROUND: Us = Us(0x422900);
/// The level running (its record; `[level + 0x7c]` the background's).
const LEVEL: Us = Us(0x814264);
/// The view (`[0x470950]`): turn at +0x2a, tilt at +0x28 (whole, 4096 a turn).
const VIEW_PTR: Us = Us(0x470950);
/// The background's tilt offset (an angle the background adds to the camera's tilt).
const BACKGROUND_TILT: Us = Us(0x5dc548);

/// The background scrolls by whole pixels of the camera's whole angles: x = turn * width *
/// tile / 4096 rounded, y = tilt * rows * tile / 2048 cut; the tiles at minus these. In a picture between frames the angles have fractions (`pictures::fractions`): it
/// stepped while the 3D turned smoothly. Its tiles are moved by the rest of the exact scroll.
pub fn background(c: &mut Cpu) {
    let f = crate::pictures::fractions();
    let shift = (SUBPIXEL.get() && (f[0] != 0.0 || f[1] != 0.0))
        .then(background_rest)
        .flatten();
    // the tiles (and the sky's fill below the horizon, 0x443a70) lie at minus the scroll;
    // Glide's units are twice the 320x240 pixels
    let shift = shift.map(|(dx, dy)| ((-2.0 * dx) as f32, (-2.0 * dy) as f32));
    if glide::filters_all() {
        // each tile is a texture of its own, the filter would stop at its edges: the tiles as
        // they are, then filtered (and moved) as one picture; a texel is a 320x240 pixel
        glide::tiles(true);
        call_original(c, BACKGROUND.at());
        glide::tiles(false);
        glide::smooth_tiles(2.0, shift.unwrap_or_default());
        return;
    }
    BACKGROUND_SHIFT.set(shift);
    call_original(c, BACKGROUND.at());
    BACKGROUND_SHIFT.set(None);
}

/// The background's exact scroll minus the game's (x, y; 320x240 pixels).
fn background_rest() -> Option<(f64, f64)> {
    let m = mem();
    let level = m.rd32(LEVEL.at());
    let view = m.rd32(VIEW_PTR.at());
    if level < 0x10000 || view < 0x10000 {
        return None;
    }
    let b = m.rd32(level + 0x7c);
    if b < 0x10000 {
        return None;
    }
    let f = crate::pictures::fractions();
    let tile = m.rd16(b + 0x20) as i32;
    let width = m.rd16(b + 0x18) as i32;
    let rows = if tile == 8 { 0x50 } else { 0x28 };
    // across: the turn negated, 0..4096, rounded
    let e = -(m.rd16(view + 0x2a) as i16 as i32) & 0xfff;
    let x = (e * width * tile + 0x800) >> 12;
    let xe = (e as f64 - f[1]) * (width * tile) as f64 / 4096.0;
    // up and down: the tilt and the background's own, around 0, cut towards 0
    let mut p = (m.rd16(view + 0x28) as i32 + m.rd16(BACKGROUND_TILT.at()) as i32 + 0x400) & 0xfff;
    if p > 0x800 {
        p -= 0x1000;
    }
    let y = p * rows * tile / 2048;
    let ye = (p as f64 + f[0]) * (rows * tile) as f64 / 2048.0;
    Some((xe - x as f64, ye - y as f64))
}

/// Glide's vertex (at `v`): at the exact place if it is a corner of the polygon being drawn.
pub fn vertex(v: u32, x: f32, y: f32) -> Option<(f32, f32)> {
    if let Some((dx, dy)) = BACKGROUND_SHIFT.get() {
        // (a vertex on the screen's edge stays: the sky's fill and a tile ending there would
        // leave a gap of a pixel along it)
        let edge = |v: f32, end: f32| v <= 0.0 || v >= end;
        let dx = if edge(x, 640.0) { 0.0 } else { dx };
        let dy = if edge(y, 480.0) { 0.0 } else { dy };
        return Some((x + dx, y + dy));
    }
    let (corners, n) = CORNERS.get();
    let corners = &corners[..n];
    if corners.is_empty() {
        count(2);
        return None;
    }
    let found = corners.iter().find(|p| p.v == v && p.x == x && p.y == y);
    match found {
        Some(p) => {
            count(0);
            Some((x + p.dx, y + p.dy))
        }
        None => {
            count(1);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner(v: u32, dx: f32) -> Corner {
        Corner {
            v,
            x: 520.0,
            y: 242.0,
            dx,
            dy: 0.0,
        }
    }

    /// Two corners at the same whole pixel each get their own exact place.
    #[test]
    fn corners_at_one_pixel_stay_apart() {
        let esp = 0x3f_fcb0;
        let v = [0, 1].map(|k| vertex_of(esp, 0, k));
        let mut corners = [Corner::default(); 4];
        corners[0] = corner(v[0], 0.25);
        corners[1] = corner(v[1], 1.5);
        CORNERS.set((corners, 2));
        assert_eq!(vertex(v[0], 520.0, 242.0), Some((520.25, 242.0)));
        assert_eq!(vertex(v[1], 520.0, 242.0), Some((521.5, 242.0)));
        CORNERS.set(Default::default());
    }

    /// A mirrored polygon's corners reach the drawer swapped in pairs (0x449d70).
    #[test]
    fn mirrored_polygons_swap_their_corners() {
        let esp = 0x3f_fcb0;
        let order = |flags| [0, 1, 2, 3].map(|k| vertex_of(esp, flags, k));
        let [a, b, c, d] = order(0x13);
        assert_eq!(order(0x15 | MIRRORED), [b, a, d, c]);
    }
}
