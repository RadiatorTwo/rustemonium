//! What moves in a level, put between its last two logic frames while a picture is drawn
//! (recomp_kit GUIDE 8b, step 3). Every picture shows the level a little more than a frame
//! late (`LogicClock::alpha`): the camera and the objects are set to their places at that time
//! for the drawing; the picture puts everything back afterwards (`frames.rs`), so the logic
//! only ever sees its own values.
//!
//! - The camera (`VIEW`): its place at +4 (x, y, z), the point it looks at at +0x10, its angles
//!   at +0x28 (three 16-bit angles, 4096 a turn); the drawing builds its matrix from them
//!   (`CAMERA_MATRIX`). Whole angles alone made the picture shake while the camera turned
//!   (GUIDE 8b point 7): the matrix is mixed from the ones at the whole angles around.
//! - The objects: a tree from the level (`[level + 8]` the first, each one's next at +4, its
//!   own first child at +8), the players' list (`PLAYERS`, the next at +0) and the player in
//!   control (`PLAYER`, not always 4-aligned). An object's place (x, y, z, relative to its
//!   parent) is where its kind (`[object + 0xc]`) keeps it (`place_offset`, as 0x4128b0 draws
//!   it); kind 5 has a rotation at +0x28 (a quaternion w, x, y, z, 0x8000 = 1; w = 0x8000 alone:
//!   none). The other kinds' +0x28 is something else.

use recomp::ver::Us;
use std::collections::HashMap;
use std::sync::Mutex;
use win32::platform::mem;
use win32::platform::tween::{Hist, lerp};

/// The camera (the view's record, `[0x470950]`).
const VIEW: Us = Us(0x814cd0);
/// The level running (its record).
const LEVEL: Us = Us(0x814264);
/// The players' list.
const PLAYERS: Us = Us(0x81915c);
/// The camera matrix's translation (built from `VIEW` by 0x412000).
const CAMERA_TRANSLATION: Us = Us(0x46ceb4);
/// The player in control (what 0x425200 gives).
const PLAYER: Us = Us(0x5e4bec);

/// The most objects followed (a broken list ends there).
const MOST: usize = 4096;

/// The most an object or the camera moves in a logic frame to be interpolated (a step of each
/// axis): more is a jump (put back to a start, the camera cut).
const MAX_STEP: i64 = 0x2000;

/// The most a rotation turns in a frame to be interpolated (cos of half the turn: 60°).
const MAX_TURN_COS: f64 = 0.866;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Camera {
    at: [i32; 3],
    look: [i32; 3],
    angles: [i16; 3],
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Pose {
    /// where the place is in the object (by its kind)
    at_offset: u32,
    at: [i32; 3],
    /// (objects of `KIND_QUATERNION`)
    rot: Option<[i32; 4]>,
}

#[derive(Default)]
struct Noted {
    camera: Option<Hist<Camera>>,
    objects: HashMap<u32, Hist<Pose>>,
}

static NOTED: Mutex<Option<Noted>> = Mutex::new(None);

fn read_camera() -> Camera {
    let m = mem();
    let v = VIEW.at();
    let d = |a: u32| m.rd32(a) as i32;
    Camera {
        at: std::array::from_fn(|k| d(v + 4 + 4 * k as u32)),
        look: std::array::from_fn(|k| d(v + 0x10 + 4 * k as u32)),
        angles: std::array::from_fn(|k| m.rd16(v + 0x28 + 2 * k as u32) as i16),
    }
}

fn write_camera(c: &Camera) {
    let m = mem();
    let v = VIEW.at();
    for k in 0..3u32 {
        m.wr32(v + 4 + 4 * k, c.at[k as usize] as u32);
        m.wr32(v + 0x10 + 4 * k, c.look[k as usize] as u32);
        m.wr16(v + 0x28 + 2 * k, c.angles[k as usize] as u16);
    }
}

/// The kind of object (`[object + 0xc]`) whose rotation is a quaternion at +0x28 (0x4128b0);
/// the others keep other things there.
const KIND_QUATERNION: u8 = 5;

/// Where an object of a kind (`[object + 0xc]`) keeps its place (x, y, z), as 0x4128b0 draws
/// it; None for kinds whose place is not known (3, 9): they are not interpolated.
fn place_offset(kind: u8) -> Option<u32> {
    match kind {
        0 | 5 => Some(0x10),
        2 | 4 | 6 => Some(0x14),
        7 => Some(0x18),
        8 => Some(0x1c),
        _ => None,
    }
}

fn read_pose(o: u32) -> Option<Pose> {
    let m = mem();
    let kind = m.rd8(o + 0xc);
    let at = place_offset(kind)?;
    Some(Pose {
        at_offset: at,
        at: std::array::from_fn(|k| m.rd32(o + at + 4 * k as u32) as i32),
        rot: (kind == KIND_QUATERNION)
            .then(|| std::array::from_fn(|k| m.rd32(o + 0x28 + 4 * k as u32) as i32)),
    })
}

fn write_pose(o: u32, p: &Pose) {
    let m = mem();
    for k in 0..3u32 {
        m.wr32(o + p.at_offset + 4 * k, p.at[k as usize] as u32);
    }
    if let Some(rot) = p.rot {
        for k in 0..4u32 {
            m.wr32(o + 0x28 + 4 * k, rot[k as usize] as u32);
        }
    }
}

/// The objects there are now: the level's tree and the players.
fn objects() -> Vec<u32> {
    let m = mem();
    // (objects need not be aligned: the player at 0x1b87861)
    let ok = |a: u32| a >= 0x10000;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let level = m.rd32(LEVEL.at());
    let mut stack = Vec::new();
    if ok(level) {
        stack.push(m.rd32(level + 8));
    }
    // each entry: the first of a list of siblings
    while let Some(mut o) = stack.pop() {
        while ok(o) && out.len() < MOST && seen.insert(o) {
            out.push(o);
            stack.push(m.rd32(o + 8));
            o = m.rd32(o + 4);
        }
    }
    let mut o = m.rd32(PLAYERS.at());
    while ok(o) && out.len() < MOST && seen.insert(o) {
        out.push(o);
        o = m.rd32(o);
    }
    let p = m.rd32(PLAYER.at());
    if ok(p) && seen.insert(p) {
        out.push(p);
    }
    out
}

/// After logic frame `frame`: where everything is.
pub fn noted(frame: u64) {
    let mut n = NOTED.lock().unwrap();
    let old = n.take().unwrap_or_default();
    let all = objects();
    let objects = all
        .into_iter()
        .filter_map(|o| Some((o, Hist::note(old.objects.get(&o), frame, read_pose(o)?))))
        .collect();
    *n = Some(Noted {
        camera: Some(Hist::note(old.camera.as_ref(), frame, read_camera())),
        objects,
    });
}

/// Out of the loop: nothing to interpolate from.
pub fn forget() {
    *NOTED.lock().unwrap() = None;
}

fn near(a: &[i32; 3], b: &[i32; 3]) -> bool {
    (0..3).all(|k| (b[k] as i64 - a[k] as i64).abs() <= MAX_STEP)
}

fn mix3(a: &[i32; 3], b: &[i32; 3], alpha: u32) -> [i32; 3] {
    std::array::from_fn(|k| lerp(a[k] as i64, b[k] as i64, alpha) as i32)
}

/// 16-bit angles of 4096 a turn, the short way round (kept unmasked, as the game keeps them):
/// the whole angle below and the fraction above it.
fn mix_angle(a: i16, b: i16, alpha: u32) -> (i16, f64) {
    let d = ((b as i32 - a as i32 + 2048) & 4095) - 2048;
    let v = a as f64 + d as f64 * alpha as f64 / 256.0;
    let whole = v.floor();
    (whole as i32 as i16, v - whole)
}

/// The camera between `a` and `b`, and the fractions of its angles (the game's are whole).
fn mix_camera(a: &Camera, b: &Camera, alpha: u32) -> Option<(Camera, [f64; 3])> {
    if !near(&a.at, &b.at) || !near(&a.look, &b.look) {
        return None;
    }
    let angles: [(i16, f64); 3] =
        std::array::from_fn(|k| mix_angle(a.angles[k], b.angles[k], alpha));
    Some((
        Camera {
            at: mix3(&a.at, &b.at, alpha),
            look: mix3(&a.look, &b.look, alpha),
            angles: angles.map(|a| a.0),
        },
        angles.map(|a| a.1),
    ))
}

/// The fractions of the camera's angles in the picture being drawn (`camera_matrix`).
static FRACTIONS: Mutex<[f64; 3]> = Mutex::new([0.0; 3]);

/// A quaternion (w, x, y, z; 0x8000 = 1) the short way; `w = 0x8000` with the rest 0 is none.
fn mix_rotation(a: &[i32; 4], b: &[i32; 4], alpha: u32) -> Option<[i32; 4]> {
    if a == b {
        return Some(*b);
    }
    let f = |q: &[i32; 4]| q.map(|v| v as f64 / 32768.0);
    let (qa, mut qb) = (f(a), f(b));
    let len = |q: &[f64; 4]| q.iter().map(|v| v * v).sum::<f64>().sqrt();
    if (len(&qa) - 1.0).abs() > 0.05 || (len(&qb) - 1.0).abs() > 0.05 {
        return None;
    }
    let mut dot: f64 = (0..4).map(|i| qa[i] * qb[i]).sum();
    if dot < 0.0 {
        qb = qb.map(|v| -v);
        dot = -dot;
    }
    if dot < MAX_TURN_COS {
        return None;
    }
    let t = alpha as f64 / 256.0;
    let q: [f64; 4] = std::array::from_fn(|i| qa[i] + (qb[i] - qa[i]) * t);
    let n = len(&q);
    Some(q.map(|v| (v / n * 32768.0).round() as i32))
}

fn mix_pose(a: &Pose, b: &Pose, alpha: u32) -> Option<Pose> {
    // (another kind of object now at the same address)
    if a.at_offset != b.at_offset || !near(&a.at, &b.at) {
        return None;
    }
    // no rotation in either (w = 0x8000 marks none): only the place
    let rot = match (a.rot, b.rot) {
        (Some(ra), Some(rb)) if ra[0] != 0x8000 && rb[0] != 0x8000 => {
            Some(mix_rotation(&ra, &rb, alpha)?)
        }
        _ => b.rot,
    };
    Some(Pose {
        at_offset: b.at_offset,
        at: mix3(&a.at, &b.at, alpha),
        rot,
    })
}

/// Before a picture is drawn: everything at `alpha` / 256 of the way from the last logic frame
/// to the newest (the picture puts it all back after drawing). Only what is still as the newest
/// logic frame left it.
pub fn place(alpha: Option<u32>) {
    *FRACTIONS.lock().unwrap() = [0.0; 3];
    let Some(alpha) = alpha else {
        return;
    };
    let n = NOTED.lock().unwrap();
    let Some(n) = n.as_ref() else {
        return;
    };
    if let Some(h) = &n.camera
        && let Some(prev) = h.prev
        && read_camera() == h.cur
        && let Some((c, fractions)) = mix_camera(&prev, &h.cur, alpha)
    {
        write_camera(&c);
        *FRACTIONS.lock().unwrap() = fractions;
    }
    for (&o, h) in &n.objects {
        let Some(prev) = h.prev else {
            continue;
        };
        if read_pose(o) != Some(h.cur) {
            continue;
        }
        if let Some(p) = mix_pose(&prev, &h.cur, alpha) {
            if p != h.cur {
                MIXED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            write_pose(o, &p);
        }
    }
    NOTED_N.fetch_add(n.objects.len() as u64, std::sync::atomic::Ordering::Relaxed);
}

/// Objects followed and objects put between frames, over all pictures (`--frame-log`).
pub static NOTED_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static MIXED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// For a picture log: the camera's place and the first player's, as the picture draws them.
pub fn sample() -> String {
    let c = read_camera();
    let o = mem().rd32(PLAYER.at());
    let p = (o >= 0x10000)
        .then(|| read_pose(o))
        .flatten()
        .map_or([0; 3], |p| p.at);
    format!(
        "{} {} {} {} {} {}",
        c.at[0], c.at[1], c.at[2], p[0], p[1], p[2]
    )
}

/// Builds the camera's matrix (0x46ce90: rotation, then the translation at `CAMERA_TRANSLATION`)
/// from `VIEW`, in each picture.
pub const CAMERA_MATRIX: Us = Us(0x412000);

/// The camera matrix the last picture was drawn with (rotation's first row, translation).
static DRAWN: Mutex<[i32; 6]> = Mutex::new([0; 6]);

/// What `CAMERA_MATRIX` writes: the matrix, its transpose and copies, the view's planes in
/// camera space; all linear in the rotation's elements.
const CAMERA_OUT: (Us, Us) = (Us(0x46ce60), Us(0x46cfdc));

/// The camera's matrix; in a picture with fractions of angles (`FRACTIONS`), from the game's
/// matrices at the whole angles below and one above each, mixed by the fractions. The game
/// keeps its angles whole (1/4096 of a turn): a camera turning slowly turned by a whole unit
/// every few pictures and stood in between (GUIDE 8b, point 7). One unit is a small angle
/// (0.09°): mixing the matrices linearly is as good as building one for the angle.
pub fn camera_matrix(c: &mut recomp::rt::Cpu) {
    // our own calls of it below come here too: the game's
    static MIXING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::Relaxed;
    if MIXING.load(Relaxed) {
        return recomp::rt::call_original(c, CAMERA_MATRIX.at());
    }
    let f = *FRACTIONS.lock().unwrap();
    if !crate::frames::in_picture() || f.iter().all(|&x| x == 0.0) {
        recomp::rt::call_original(c, CAMERA_MATRIX.at());
    } else {
        MIXING.store(true, Relaxed);
        let m = mem();
        let (lo, hi) = (CAMERA_OUT.0.at(), CAMERA_OUT.1.at());
        let read = || -> Vec<i32> { (lo..hi).step_by(4).map(|a| m.rd32(a) as i32).collect() };
        win32::platform::guest_call(c, CAMERA_MATRIX.at(), &[]);
        let base = read();
        let mut sum: Vec<f64> = base.iter().map(|&v| v as f64).collect();
        for (k, &fk) in f.iter().enumerate() {
            if fk == 0.0 {
                continue;
            }
            let a = VIEW.at() + 0x28 + 2 * k as u32;
            let whole = m.rd16(a);
            m.wr16(a, whole.wrapping_add(1));
            win32::platform::guest_call(c, CAMERA_MATRIX.at(), &[]);
            m.wr16(a, whole);
            for (s, (&b, v)) in sum.iter_mut().zip(base.iter().zip(read())) {
                *s += fk * (v as f64 - b as f64);
            }
        }
        MIXING.store(false, Relaxed);
        for (k, s) in sum.iter().enumerate() {
            m.wr32(lo + 4 * k as u32, s.round() as i32 as u32);
        }
        // cdecl, no arguments: the return address
        c.r[recomp::rt::ESP] += 4;
    }
    let m = mem();
    let r = CAMERA_TRANSLATION.at() - 0x24;
    let t = CAMERA_TRANSLATION.at();
    *DRAWN.lock().unwrap() = [
        m.rd32(r) as i32,
        m.rd32(r + 4) as i32,
        m.rd32(r + 8) as i32,
        m.rd32(t) as i32,
        m.rd32(t + 4) as i32,
        m.rd32(t + 8) as i32,
    ];
}

/// For a picture log, after drawing: what the renderer used, the camera matrix (its first row
/// and its translation) as 0x412000 built it.
pub fn sample_drawn() -> String {
    let d = *DRAWN.lock().unwrap();
    format!("{} {} {} {} {} {}", d[0], d[1], d[2], d[3], d[4], d[5])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_short_way() {
        assert_eq!(mix_angle(4000, 100, 128), (4000 + 98, 0.0));
        assert_eq!(mix_angle(100, 300, 64), (150, 0.0));
        assert_eq!(mix_angle(-100, 100, 128), (0, 0.0));
        // between whole angles
        assert_eq!(mix_angle(10, 11, 64), (10, 0.25));
        assert_eq!(mix_angle(10, 9, 64), (9, 0.75));
    }

    #[test]
    fn rotation_halfway() {
        // a turn of 30° about z: (cos 15°, 0, 0, sin 15°); halfway 15°
        let q = |deg: f64| {
            let h = deg.to_radians() / 2.0;
            [
                (h.cos() * 32768.0).round() as i32,
                0,
                0,
                (h.sin() * 32768.0).round() as i32,
            ]
        };
        let m = mix_rotation(&q(0.0), &q(30.0), 128).unwrap();
        let want = q(15.0);
        assert!(
            (0..4).all(|k| (m[k] - want[k]).abs() <= 40),
            "{m:?} {want:?}"
        );
        // a quarter turn in a frame: not interpolated
        assert_eq!(mix_rotation(&q(0.0), &q(90.0), 128), None);
    }
}
