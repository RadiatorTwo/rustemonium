//! The Xan videos (the intros, the outros) at full size, smoothed.
//!
//! The game plays them through XANLIB.DLL into Glide's frame buffer: `DrawFrameXD` with flag 2
//! draws the 320x240 video twice as large, but it doubles only the pixels across and writes
//! every other line (rows 0, 2, 4...), so the lines between stayed black, as in the original.
//! After it drew a picture we scale the video's own pixels up again with bilinear filtering
//! over the whole 640x480 (every line and pixel, centred: no shift of half a pixel).

use recomp::rt::{Cpu, call_original};
use win32::platform::{arg, mem};

/// XANLIB's `DrawFrameXD(decoder, destination, stride, flags)` (cdecl; at the DLL's own base,
/// not mapped by version). Flags: 1 clears the decoder's buffer first, 2 twice as large (every
/// other line), 4 `stride` is given (in pixels), 8 bottom up. The decoder: +0x0c the video's
/// width, +0x10 its height.
pub const DRAW_FRAME: u32 = 0x9000_2e60;

/// Twice as large (`DRAW_FRAME`'s flags).
const DOUBLE: u32 = 2;
/// The stride is given.
const STRIDE: u32 = 4;

pub fn draw_frame(c: &mut Cpu) {
    let m = mem();
    let (decoder, dest, stride, flags) = (arg(c, 0), arg(c, 1), arg(c, 2), arg(c, 3));
    call_original(c, DRAW_FRAME);
    // only the game's Glide path asks for twice the size: 16 bits a pixel (RGB565), the frame
    // buffer's stride in pixels
    if c.r[0] == 0 || dest == 0 || flags & (DOUBLE | STRIDE) != DOUBLE | STRIDE {
        return;
    }
    let (w, h) = (m.rd32(decoder + 0x0c), m.rd32(decoder + 0x10));
    if w == 0 || h == 0 || w > 1024 || h > 1024 || 2 * w > stride {
        return;
    }
    smooth(dest, stride, w as usize, h as usize);
}

/// The video's pixels: every other pixel of the even rows.
fn smooth(dest: u32, stride: u32, w: usize, h: usize) {
    let m = mem();
    let row_bytes = 4 * w; // 2w pixels of 2 bytes
    let row = |y: usize| dest + (2 * y) as u32 * stride * 2;
    let mut src = Vec::with_capacity(w * h);
    for y in 0..h {
        let r = m.slice(row(y), row_bytes);
        let (pairs, _) = r.as_chunks::<4>();
        src.extend(pairs.iter().map(|p| unpack(u16::from_le_bytes([p[0], p[1]]))));
    }
    // across: the two pixels of each source pixel, a quarter towards its neighbours
    let mut across = vec![[0u32; 3]; 2 * w * h];
    for y in 0..h {
        let s = &src[y * w..][..w];
        let d = &mut across[y * 2 * w..][..2 * w];
        for x in 0..w {
            d[2 * x] = mix(s[x], s[x.saturating_sub(1)]);
            d[2 * x + 1] = mix(s[x], s[(x + 1).min(w - 1)]);
        }
    }
    // down: the same between the rows, written as whole lines
    let mut line = vec![0u8; row_bytes];
    for y in 0..h {
        let here = &across[y * 2 * w..][..2 * w];
        for (k, other) in [y.saturating_sub(1), (y + 1).min(h - 1)].into_iter().enumerate() {
            let there = &across[other * 2 * w..][..2 * w];
            for (x, p) in line.as_chunks_mut::<2>().0.iter_mut().enumerate() {
                *p = pack(mix(here[x], there[x])).to_le_bytes();
            }
            m.slice(row(y) + (k as u32) * stride * 2, row_bytes)
                .copy_from_slice(&line);
        }
    }
}

/// RGB565 as its three channels.
fn unpack(p: u16) -> [u32; 3] {
    let p = p as u32;
    [p >> 11, (p >> 5) & 0x3f, p & 0x1f]
}

/// Three quarters of `a`, a quarter of `b`, without dividing: the result is 4 times as large
/// (across, then down: 16 times, taken out by `pack`).
fn mix(a: [u32; 3], b: [u32; 3]) -> [u32; 3] {
    [0, 1, 2].map(|i| 3 * a[i] + b[i])
}

/// Back to RGB565 from channels 16 times as large (two `mix`es), rounded.
fn pack(c: [u32; 3]) -> u16 {
    let [r, g, b] = c.map(|v| (v + 8) / 16);
    ((r << 11) | (g << 5) | b) as u16
}
