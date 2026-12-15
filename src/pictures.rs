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
//!   it), its rotation too (`rotation_offset`: a quaternion w, x, y, z, 0x8000 = 1; w = 0x8000:
//!   none, the rest is then something else). Kinds 3 and 9 have no place of their own: they are
//!   drawn with their parent's matrix and so follow it.
//! - The players (0x40c020 draws them): the place at +0x10, the turn at +0x4c, three angles at
//!   +0x50 when +0x4c is 0x10000, else a quaternion there. Their children (`[player + 8]`, a
//!   tree drawn by 0x40fa90 like the level's) are the body's parts: their quaternions are the
//!   animation.
//! - Jumps (`MAX_STEP`, `MAX_TURN`) are not mixed. A camera left where the newest frame put it
//!   while the player was drawn between frames made the player jump ahead and slide back.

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
/// axis): more is a jump (put back to a start, the camera cut). The camera following a running
/// player moves up to ~0x7000 a frame and the point it looks at ~0x9000 (the demo); jumps were
/// 0x30000 and more. (At 0x2000 a quarter of the frames left the camera where the newest frame
/// put it while the player was drawn between frames: the player jumped ahead and slid back.)
const MAX_STEP: i64 = 0x20000;

/// The most a rotation turns in a frame to be interpolated (degrees). Limbs swing fast: in the
/// demo some turned 60..150° in a frame (a few a second), and were left at 30 Hz by a limit of
/// 60°. More than this is near a half turn, where the way round is not known (or a cut).
const MAX_TURN_DEG: f64 = 150.0;

/// cos of half of `MAX_TURN_DEG` (the quaternions' dot product).
fn max_turn_cos() -> f64 {
    (MAX_TURN_DEG / 2.0).to_radians().cos()
}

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
    rot: Rot,
}

/// How an object is turned.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Rot {
    /// not known (or not turned)
    None,
    /// a quaternion (w, x, y, z; 0x8000 = 1) at an offset: objects at `rotation_offset`,
    /// players at +0x4c
    Quat(u32, [i32; 4]),
    /// a player's three angles (+0x50, +0x54, +0x58; 4096 a turn, 16 bits used) when its +0x4c
    /// is `PLAYER_ANGLES`
    Angles([i32; 3]),
}

/// A player's +0x4c when it is turned by angles, not by a quaternion (0x40c020).
const PLAYER_ANGLES: i32 = 0x10000;

#[derive(Default)]
struct Noted {
    camera: Option<Hist<Camera>>,
    /// by address: a player (`read_pose`), where it was
    objects: HashMap<u32, (bool, Hist<Pose>)>,
    /// those to be put between the last two logic frames: address, a player, where it was, where
    /// it is. (Of ~1000 objects in a level ~20 move: going through all of them at each picture
    /// was 6 % of the game thread.)
    moving: Vec<(u32, bool, Pose, Pose)>,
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

/// Where an object of a kind (`[object + 0xc]`) keeps its rotation, a quaternion (0x4128b0
/// passes it to 0x410300): kind 0 at +0x4c, 2 at +0x20, 5 at +0x28. Kinds 4, 6, 7 and 8 are
/// not turned (or work their turn out while drawn).
fn rotation_offset(kind: u8) -> Option<u32> {
    match kind {
        0 => Some(0x4c),
        2 => Some(0x20),
        5 => Some(0x28),
        _ => None,
    }
}

/// Where an object of a kind (`[object + 0xc]`) keeps its place (x, y, z), as 0x4128b0 draws
/// it. Kinds 3 and 9 have none: they are drawn with their parent's matrix (3 copies it to
/// `[object + 0x20]`, 9 to the record at `[object + 0x24]`, 0x414730), so they follow their
/// parent between frames; kind 1 is not drawn.
fn place_offset(kind: u8) -> Option<u32> {
    match kind {
        0 | 5 => Some(0x10),
        2 | 4 | 6 => Some(0x14),
        7 => Some(0x18),
        8 => Some(0x1c),
        _ => None,
    }
}

/// An object's place and turn; `player`: one of the players' list (0x40c020 draws them: the
/// place at +0x10, the turn at +0x4c), else of the level's tree (0x4128b0: by its kind).
fn read_pose(o: u32, player: bool) -> Option<Pose> {
    let m = mem();
    let d = |a: u32| m.rd32(o + a) as i32;
    let kind = m.rd8(o + 0xc);
    let at = if player { 0x10 } else { place_offset(kind)? };
    let rot = if player {
        if d(0x4c) == PLAYER_ANGLES {
            Rot::Angles(std::array::from_fn(|k| d(0x50 + 4 * k as u32)))
        } else {
            Rot::Quat(0x4c, std::array::from_fn(|k| d(0x4c + 4 * k as u32)))
        }
    } else if let Some(r) = rotation_offset(kind) {
        Rot::Quat(r, std::array::from_fn(|k| d(r + 4 * k as u32)))
    } else {
        Rot::None
    };
    Some(Pose {
        at_offset: at,
        at: std::array::from_fn(|k| d(at + 4 * k as u32)),
        rot,
    })
}

fn write_pose(o: u32, p: &Pose) {
    let m = mem();
    let put = |a: u32, v: &[i32]| {
        for (k, &v) in v.iter().enumerate() {
            m.wr32(o + a + 4 * k as u32, v as u32);
        }
    };
    put(p.at_offset, &p.at);
    match p.rot {
        Rot::None => {}
        Rot::Quat(at, q) => put(at, &q),
        Rot::Angles(a) => put(0x50, &a),
    }
}

/// The objects there are now: the level's tree and the players (true).
fn objects() -> Vec<(u32, bool)> {
    let m = mem();
    // (objects need not be aligned: the player at 0x1b87861)
    let ok = |a: u32| a >= 0x10000;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    // each entry of the stack: the first of a list of siblings
    let mut stack = Vec::new();
    let level = m.rd32(LEVEL.at());
    if ok(level) {
        stack.push(m.rd32(level + 8));
    }
    // the players, and their parts (0x40fa90 draws a player's children like the level's tree:
    // the body's parts, turned by their quaternions, are its animation)
    let mut players = Vec::new();
    let mut o = m.rd32(PLAYERS.at());
    while ok(o) && players.len() < MOST && !players.contains(&o) {
        players.push(o);
        o = m.rd32(o);
    }
    let p = m.rd32(PLAYER.at());
    if ok(p) && !players.contains(&p) {
        players.push(p);
    }
    for &p in &players {
        if out.len() < MOST && seen.insert(p) {
            out.push((p, true));
            stack.push(m.rd32(p + 8));
        }
    }
    while let Some(mut o) = stack.pop() {
        while ok(o) && out.len() < MOST && seen.insert(o) {
            out.push((o, false));
            stack.push(m.rd32(o + 8));
            o = m.rd32(o + 4);
        }
    }
    out
}

/// After logic frame `frame`: where everything is.
pub fn noted(frame: u64) {
    let mut n = NOTED.lock().unwrap();
    let old = n.take().unwrap_or_default();
    let all = objects();
    let log = *FRAME_LOG;
    let objects: HashMap<u32, (bool, Hist<Pose>)> = all
        .into_iter()
        .filter_map(|(o, player)| {
            // (the same address now another kind of object: nothing to mix with)
            let before = old.objects.get(&o).filter(|h| h.0 == player).map(|h| &h.1);
            Some((
                o,
                (player, Hist::note(before, frame, read_pose(o, player)?)),
            ))
        })
        .collect();
    let moving = objects
        .iter()
        .filter_map(|(&o, &(player, h))| Some((o, player, h.prev?, h.cur)))
        // (`--frame-log` follows the turns of all of them)
        .filter(|(_, _, prev, cur)| prev != cur || log)
        .collect();
    *n = Some(Noted {
        camera: Some(Hist::note(old.camera.as_ref(), frame, read_camera())),
        objects,
        moving,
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

/// The fractions of the camera's angles (`[view + 0x28]`, `+0x2a`, `+0x2c`) in the picture
/// being drawn: 0 outside the pictures between frames.
pub fn fractions() -> [f64; 3] {
    if crate::frames::in_picture() {
        *FRACTIONS.lock().unwrap()
    } else {
        [0.0; 3]
    }
}

/// A quaternion (w, x, y, z; 0x8000 = 1) the short way, at an even speed (slerp: big turns,
/// the limbs', went faster in the middle mixed linearly).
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
    if dot < max_turn_cos() {
        return None;
    }
    let t = alpha as f64 / 256.0;
    let half = dot.min(1.0).acos();
    let (wa, wb) = if half < 1e-4 {
        (1.0 - t, t)
    } else {
        let s = half.sin();
        (((1.0 - t) * half).sin() / s, (t * half).sin() / s)
    };
    let q: [f64; 4] = std::array::from_fn(|i| qa[i] * wa + qb[i] * wb);
    let n = len(&q);
    Some(q.map(|v| (v / n * 32768.0).round() as i32))
}

/// The most a player's angle turns in a frame to be interpolated (as `MAX_TURN_DEG`).
const MAX_TURN: i32 = (4096.0 * MAX_TURN_DEG / 360.0) as i32;

/// An angle of 4096 a turn (16 bits used) the short way; kept in 0..4096 if both were.
fn mix_turn(a: i32, b: i32, alpha: u32) -> Option<i32> {
    let d = ((b - a + 2048) & 4095) - 2048;
    if d.abs() > MAX_TURN {
        return None;
    }
    let v = a + (d as f64 * alpha as f64 / 256.0).round() as i32;
    let both = (0..4096).contains(&a) && (0..4096).contains(&b);
    Some(if both { v & 4095 } else { v })
}

fn mix_pose(a: &Pose, b: &Pose, alpha: u32) -> Option<Pose> {
    // (another kind of object now at the same address)
    if a.at_offset != b.at_offset || !near(&a.at, &b.at) {
        return None;
    }
    // a turn too fast to mix (or none known): the newest, the place still mixed
    let rot = match (a.rot, b.rot) {
        // (w = 0x8000 alone marks no rotation: other values may be left in the rest)
        (Rot::Quat(oa, ra), Rot::Quat(ob, rb))
            if oa == ob && ra[0] != 0x8000 && rb[0] != 0x8000 =>
        {
            Rot::Quat(ob, mix_rotation(&ra, &rb, alpha).unwrap_or(rb))
        }
        (Rot::Angles(ra), Rot::Angles(rb)) => {
            let m: Option<Vec<i32>> = (0..3).map(|k| mix_turn(ra[k], rb[k], alpha)).collect();
            Rot::Angles(m.map_or(rb, |m| [m[0], m[1], m[2]]))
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
    for &(o, player, prev, cur) in &n.moving {
        if read_pose(o, player) != Some(cur) {
            continue;
        }
        let drawn = match mix_pose(&prev, &cur, alpha) {
            Some(p) => {
                if p != cur {
                    MIXED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                write_pose(o, &p);
                p
            }
            None => cur,
        };
        note_turn(o, player, cur.rot, drawn.rot);
    }
    NOTED_N.fetch_add(n.objects.len() as u64, std::sync::atomic::Ordering::Relaxed);
}

/// The main menu's figures (0x43fec0 draws each: their place, turn and pose worked out, then
/// `draw_players`), as each call of `draw_players` in a menu frame found them: by (call, object).
type MenuNoted = HashMap<(u32, u32), (bool, Hist<Pose>)>;
static MENU: Mutex<Option<MenuNoted>> = Mutex::new(None);

/// In the menu's logic frame `frame`, at its `call`-th `draw_players`: the figures as drawn.
pub fn menu_noted(frame: u64, call: u32) {
    let mut n = MENU.lock().unwrap();
    let map = n.get_or_insert_with(Default::default);
    // what earlier frames left (figures gone)
    map.retain(|_, (_, h)| h.frame + 1 >= frame);
    for (o, player) in objects() {
        let Some(pose) = read_pose(o, player) else {
            continue;
        };
        let before = map.get(&(call, o)).filter(|h| h.0 == player).map(|h| &h.1);
        let h = Hist::note(before, frame, pose);
        map.insert((call, o), (player, h));
    }
}

/// In a menu picture, at its `call`-th `draw_players`: the figures between the last two logic
/// frames (the picture worked out their next frame's pose: replaced).
pub fn menu_place(call: u32, alpha: Option<u32>) {
    let Some(alpha) = alpha else {
        return;
    };
    let n = MENU.lock().unwrap();
    let Some(map) = n.as_ref() else {
        return;
    };
    for (&(k, o), (player, h)) in map {
        if k != call {
            continue;
        }
        // (another kind of object at that address now: left alone)
        if read_pose(o, *player).is_none_or(|p| p.at_offset != h.cur.at_offset) {
            continue;
        }
        let p = h
            .prev
            .and_then(|prev| mix_pose(&prev, &h.cur, alpha))
            .unwrap_or(h.cur);
        NOTED_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if p != h.cur {
            MIXED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        write_pose(o, &p);
    }
}

/// Out of the menu: nothing to interpolate from.
pub fn menu_forget() {
    *MENU.lock().unwrap() = None;
}

/// The angle (degrees) between two quaternions (0x8000 = 1).
fn turn_between(a: &[i32; 4], b: &[i32; 4]) -> f64 {
    let f = |q: &[i32; 4]| q.map(|v| v as f64 / 32768.0);
    let (a, b) = (f(a), f(b));
    let len = |q: &[f64; 4]| q.iter().map(|v| v * v).sum::<f64>().sqrt();
    let dot = (0..4).map(|i| a[i] * b[i]).sum::<f64>() / (len(&a) * len(&b));
    2.0 * dot.abs().min(1.0).acos().to_degrees()
}

/// A rotation's steps from picture to picture in one logic frame: (the frame's rotation, the
/// rotation last drawn, the largest step, all steps).
type Steps = ([i32; 4], [i32; 4], f64, f64);

/// `--frame-log`.
static FRAME_LOG: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| recomp::config::env("FRAME_LOG").is_some());

/// By object; by group of objects and size of turn: largest steps, all steps, frames.
static TURNS: Mutex<Option<(HashMap<u32, Steps>, HashMap<String, (f64, f64, u64)>)>> =
    Mutex::new(None);

/// `--frame-log`: how evenly an object's rotation is drawn over a logic frame: its largest step
/// from picture to picture against the whole turn (1 at 30 Hz, 1 / pictures a frame at best).
fn note_turn(o: u32, player: bool, cur: Rot, drawn: Rot) {
    let (true, Rot::Quat(_, c), Rot::Quat(_, d)) = (*FRAME_LOG, cur, drawn) else {
        return;
    };
    let mut t = TURNS.lock().unwrap();
    let (by_object, groups) = t.get_or_insert_with(Default::default);
    if by_object.len() > 4 * MOST {
        by_object.clear();
    }
    let e = by_object.entry(o).or_insert((c, d, 0.0, 0.0));
    if e.0 != c {
        // a new logic frame: the last one's steps
        if e.3 > 0.5 {
            let group = if player {
                "players".to_string()
            } else {
                format!("kind {}", mem().rd8(o + 0xc))
            };
            let size = if e.3 >= 60.0 { ">= 60°" } else { "< 60°" };
            let g = groups.entry(format!("{group}, {size}")).or_default();
            g.0 += e.2;
            g.1 += e.3;
            g.2 += 1;
        }
        *e = (c, e.1, 0.0, 0.0);
    }
    let step = turn_between(&e.1, &d);
    e.1 = d;
    e.2 = e.2.max(step);
    e.3 += step;
}

/// For `--frame-log`: the turns since the last call, a line a group.
pub fn turns_report() -> Vec<String> {
    let mut t = TURNS.lock().unwrap();
    let Some((_, groups)) = t.as_mut() else {
        return Vec::new();
    };
    let mut v: Vec<String> = groups
        .drain()
        .map(|(k, (largest, all, n))| {
            format!(
                "{k}: largest step {:.3} of the turn ({n} frames)",
                largest / all
            )
        })
        .collect();
    v.sort();
    v
}

/// Objects followed and objects put between frames, over all pictures (`--frame-log`).
pub static NOTED_N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static MIXED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// For a picture log: the camera's place, the player's in control, the camera's whole angles and
/// their fractions, as the picture draws them.
pub fn sample() -> String {
    let c = read_camera();
    let o = mem().rd32(PLAYER.at());
    let p = (o >= 0x10000)
        .then(|| read_pose(o, true))
        .flatten()
        .map_or([0; 3], |p| p.at);
    let f = *FRACTIONS.lock().unwrap();
    format!(
        "{} {} {} {} {} {} {} {} {} {:.3} {:.3} {:.3}",
        c.at[0],
        c.at[1],
        c.at[2],
        p[0],
        p[1],
        p[2],
        c.angles[0],
        c.angles[1],
        c.angles[2],
        f[0],
        f[1],
        f[2]
    )
}

/// Builds the camera's matrix (0x46ce90: rotation, then the translation at `CAMERA_TRANSLATION`)
/// from `VIEW`, in each picture.
pub const CAMERA_MATRIX: Us = Us(0x412000);

/// The camera matrix the last picture was drawn with (rotation by rows, translation).
static DRAWN: Mutex<[i32; 12]> = Mutex::new([0; 12]);

/// A rotation matrix from three angles (cdecl: the matrix (3×3, 4096 = 1), a sine table, then
/// the angles as `CAMERA_MATRIX` passes them: `-[view + 0x28]`, `-[view + 0x2a]`,
/// `0x800 - [view + 0x2c]`, 16 bits each).
pub const ROTATION: Us = Us(0x410410);
/// Where `CAMERA_MATRIX` goes on after `ROTATION`: the translation (`-(R · place) >> 12`), the
/// transpose and copies and the view's planes, all from the rotation.
const ROTATION_RETURN: Us = Us(0x412035);

/// The camera's matrix (for the picture log what it drew).
pub fn camera_matrix(c: &mut recomp::rt::Cpu) {
    recomp::rt::call_original(c, CAMERA_MATRIX.at());
    let m = mem();
    let r = CAMERA_TRANSLATION.at() - 0x24;
    *DRAWN.lock().unwrap() = std::array::from_fn(|k| m.rd32(r + 4 * k as u32) as i32);
}

/// The camera's rotation; in a picture with fractions of angles (`FRACTIONS`), from the game's
/// rotations at the whole angles and one further each, mixed by the fractions. The game keeps
/// its angles whole (1/4096 of a turn): a camera turning slowly turned by a whole unit every few
/// pictures and stood in between (GUIDE 8b, point 7). One unit is a small angle (0.09°): mixing
/// linearly is as good as building the rotation for the angle. Only the rotation is mixed: the
/// game works the translation out of the rounded rotation (`ROTATION_RETURN`), so the two fit.
/// (Mixing all of `CAMERA_MATRIX`'s output, the rounding of the rotation times the camera's
/// place, millions, was not in the translation: the picture shook with the fractions, the
/// player by up to 0.5% of its distance.)
pub fn rotation(c: &mut recomp::rt::Cpu) {
    let m = mem();
    let sp = c.r[recomp::rt::ESP];
    let f = *FRACTIONS.lock().unwrap();
    if m.rd32(sp) != ROTATION_RETURN.at()
        || !crate::frames::in_picture()
        || f.iter().all(|&x| x == 0.0)
    {
        return recomp::rt::call_original(c, ROTATION.at());
    }
    let args: [u32; 5] = std::array::from_fn(|k| m.rd32(sp + 4 + 4 * k as u32));
    let out = args[0];
    let read = || -> [i32; 9] { std::array::from_fn(|k| m.rd32(out + 4 * k as u32) as i32) };
    // (the calls come back here, from another return address: the game's)
    win32::platform::guest_call(c, ROTATION.at(), &args);
    let base = read();
    let mut sum = base.map(|v| v as f64);
    for (k, &fk) in f.iter().enumerate() {
        if fk == 0.0 {
            continue;
        }
        // every angle goes in negated: one unit further is one less (in the low 16 bits)
        let mut a = args;
        let v = a[2 + k];
        a[2 + k] = (v & 0xffff_0000) | (v as u16).wrapping_sub(1) as u32;
        win32::platform::guest_call(c, ROTATION.at(), &a);
        for (s, (&b, v)) in sum.iter_mut().zip(base.iter().zip(read())) {
            *s += fk * (v - b) as f64;
        }
    }
    for (k, s) in sum.iter().enumerate() {
        m.wr32(out + 4 * k as u32, s.round() as i32 as u32);
    }
    // cdecl: only the return address
    c.r[recomp::rt::ESP] += 4;
}

/// For a picture log, after drawing: what the renderer used, the camera matrix (its rows and
/// its translation) as 0x412000 built it.
pub fn sample_drawn() -> String {
    let d = *DRAWN.lock().unwrap();
    d.map(|v| v.to_string()).join(" ")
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
    fn player_angles_short_way() {
        assert_eq!(mix_turn(100, 300, 128), Some(200));
        // over 0: kept in 0..4096
        assert_eq!(mix_turn(4000, 100, 128), Some(2)); // 4000 + 98, wrapped
        assert_eq!(mix_turn(100, 4000, 192), Some(4049)); // 100 - 147, wrapped
        // a turn of more than 60° in a frame: not mixed
        assert_eq!(mix_turn(0, 2048, 128), None);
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
        // a limb's fast swing: 120° in a frame, a quarter of it at a quarter (slerp)
        let m = mix_rotation(&q(0.0), &q(120.0), 64).unwrap();
        let want = q(30.0);
        assert!(
            (0..4).all(|k| (m[k] - want[k]).abs() <= 40),
            "{m:?} {want:?}"
        );
        // nearly a half turn in a frame: not interpolated
        assert_eq!(mix_rotation(&q(0.0), &q(170.0), 128), None);
    }
}
