//! The launcher's look: Pandemonium!'s own, in the style of its main menu. A plum background
//! with faint curls and sparkles, the title in bouncing gold letters, a violet plate in a gold
//! frame with gems at its corners, magenta buttons in gold frames with pale gold letters and a
//! dark shadow (the colours of `Game::palette`, measured on the main menu's screen). All of it
//! is drawn here: no picture, font or motif of the game goes into the launcher.

use launcher::Look;
use launcher::egui::epaint::TextShape;
use launcher::egui::{
    self, Color32, CornerRadius, FontId, Frame, Galley, Margin, Painter, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, TextStyle, Ui, Vec2, pos2, vec2,
};
use std::f32::consts::TAU;
use std::sync::Arc;

const PLUM_TOP: Color32 = Color32::from_rgb(78, 34, 74);
const PLUM_BOTTOM: Color32 = Color32::from_rgb(38, 14, 40);
/// the plate behind a tab's contents
const PLATE_TOP: Color32 = Color32::from_rgb(64, 46, 124);
const PLATE_BOTTOM: Color32 = Color32::from_rgb(40, 24, 82);
const WELL: Color32 = Color32::from_rgb(28, 12, 36);
const GOLD: Color32 = Color32::from_rgb(188, 127, 62);
const GOLD_HI: Color32 = Color32::from_rgb(255, 208, 99);
/// the title's letters: yellow, orange at their edge
const TITLE: Color32 = Color32::from_rgb(255, 214, 64);
const TITLE_EDGE: Color32 = Color32::from_rgb(214, 96, 24);
const FACE: Color32 = Color32::from_rgb(76, 39, 69);
const FACE_HOT: Color32 = Color32::from_rgb(184, 64, 126);
const FACE_DOWN: Color32 = Color32::from_rgb(225, 84, 151);
const TEXT: Color32 = Color32::from_rgb(255, 243, 176);
const TEXT_DIM: Color32 = Color32::from_rgb(196, 168, 132);
const SHADOW: Color32 = Color32::from_rgb(16, 4, 16);
const GEM: Color32 = Color32::from_rgb(170, 60, 220);

pub struct GameLook;

impl Look for GameLook {
    fn window_size(&self) -> ([f32; 2], [f32; 2]) {
        ([800.0, 620.0], [660.0, 520.0])
    }

    fn install(&self, ctx: &egui::Context) {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        let v = &mut style.visuals;
        v.override_text_color = Some(TEXT);
        v.panel_fill = PLUM_BOTTOM;
        v.window_fill = PLATE_BOTTOM;
        v.window_stroke = Stroke::new(1.5, GOLD);
        v.window_corner_radius = CornerRadius::same(6);
        v.menu_corner_radius = CornerRadius::same(6);
        v.extreme_bg_color = WELL;
        v.faint_bg_color = PLATE_TOP;
        v.hyperlink_color = GOLD_HI;
        v.error_fg_color = self.error_colour();
        v.warn_fg_color = GOLD_HI;
        v.selection.bg_fill = FACE_HOT;
        v.selection.stroke = Stroke::new(1.0, TEXT);
        let w = &mut v.widgets;
        for (wv, fill, stroke) in [
            (&mut w.noninteractive, PLATE_BOTTOM, alpha(GOLD, 120)),
            (&mut w.inactive, FACE, GOLD),
            (&mut w.hovered, FACE_HOT, GOLD_HI),
            (&mut w.active, FACE_DOWN, GOLD_HI),
            (&mut w.open, FACE_HOT, GOLD_HI),
        ] {
            wv.bg_fill = fill;
            wv.weak_bg_fill = fill;
            wv.bg_stroke = Stroke::new(1.0, stroke);
            wv.fg_stroke = Stroke::new(1.0, TEXT);
            wv.corner_radius = CornerRadius::same(4);
            wv.expansion = 0.0;
        }
        use egui::FontFamily::{Monospace, Proportional};
        for (s, size, family) in [
            (TextStyle::Small, 12.0, Proportional),
            (TextStyle::Body, 15.0, Proportional),
            (TextStyle::Button, 15.0, Proportional),
            (TextStyle::Heading, 22.0, Proportional),
            (TextStyle::Monospace, 14.0, Monospace),
        ] {
            style.text_styles.insert(s, FontId::new(size, family));
        }
        ctx.set_global_style(style);
    }

    fn background(&self, painter: &Painter, rect: Rect) {
        gradient(painter, rect, PLUM_TOP, PLUM_BOTTOM);

        // faint curls, as the shapes behind the main menu (not theirs: spirals of our own)
        let curl = Stroke::new(9.0, Color32::from_rgba_unmultiplied(255, 190, 255, 9));
        for (x, y, r, turn) in [
            (0.08, 0.30, 90.0, 1.0),
            (0.92, 0.22, 110.0, -1.0),
            (0.18, 0.88, 120.0, -1.0),
            (0.86, 0.84, 80.0, 1.0),
            (0.55, 0.05, 70.0, 1.0),
        ] {
            let c = pos2(rect.left() + rect.width() * x, rect.top() + rect.height() * y);
            painter.add(Shape::line(spiral(c, r, turn), curl));
        }

        // sparkles
        let mut seed = 0x5eed_u32;
        for _ in 0..36 {
            let x = rect.left() + rect.width() * rand(&mut seed);
            let y = rect.top() + rect.height() * rand(&mut seed);
            let s = 1.5 + 3.5 * rand(&mut seed);
            let a = (30.0 + 70.0 * rand(&mut seed)) as u8;
            sparkle(painter, pos2(x, y), s, alpha(GOLD_HI, a));
        }
    }

    fn header(&self, ui: &mut Ui, title: &str, version: &str) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
        let p = ui.painter();

        // the title in gold letters bouncing up and down, each tilted a little
        let size = 44.0;
        let letters: Vec<Arc<Galley>> = title
            .chars()
            .map(|c| p.layout_no_wrap(c.to_string(), FontId::proportional(size), TITLE))
            .collect();
        let mut x = rect.left() + 6.0;
        for (i, g) in letters.iter().enumerate() {
            let bounce = [-3.0, 2.0, -1.0, 3.0, -2.0][i % 5];
            let tilt: f32 = [-0.10, 0.06, -0.04, 0.09, -0.07][i % 5];
            // turned about its middle: where its top left goes then
            let half = g.size() / 2.0;
            let (s, c) = tilt.sin_cos();
            let turned = vec2(half.x * c - half.y * s, half.x * s + half.y * c);
            let at = pos2(x + half.x, rect.center().y + bounce) - turned;
            // orange edge and dark shadow under the yellow, drawn heavier
            for (d, colour) in [
                (vec2(3.0, 4.0), SHADOW),
                (vec2(-1.5, 0.0), TITLE_EDGE),
                (vec2(1.5, 0.0), TITLE_EDGE),
                (vec2(0.0, -1.5), TITLE_EDGE),
                (vec2(0.0, 1.5), TITLE_EDGE),
                (vec2(0.0, 0.0), TITLE),
                (vec2(0.7, 0.0), TITLE),
            ] {
                p.add(
                    TextShape::new(at + d, g.clone(), colour)
                        .with_override_text_color(colour)
                        .with_angle(tilt),
                );
            }
            x += g.size().x + 1.5;
        }

        // right: what this is, the version in gold
        let what = p.layout_no_wrap("Launcher".into(), FontId::proportional(15.0), TEXT_DIM);
        let ver = p.layout_no_wrap(format!("v{version}"), FontId::proportional(15.0), GOLD_HI);
        let y = rect.top() + 8.0;
        let vx = rect.right() - ver.size().x - 4.0;
        shadowed(p, pos2(vx, y), &ver, GOLD_HI);
        shadowed(p, pos2(vx - what.size().x - 8.0, y), &what, TEXT_DIM);
    }

    fn tab(&self, ui: &mut Ui, text: &str, size: Vec2, on: bool) -> Response {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let hot = response.hovered() && ui.is_enabled();
        let face = if on {
            FACE_DOWN
        } else if hot {
            FACE_HOT
        } else {
            FACE
        };
        plaque(ui.painter(), rect, face, if on || hot { GOLD_HI } else { GOLD }, true);
        let g = ui
            .painter()
            .layout_no_wrap(text.to_string(), FontId::proportional(15.0), TEXT);
        shadowed(ui.painter(), rect.center() - g.size() / 2.0, &g, TEXT);
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    }

    fn panel(&self, painter: &Painter, rect: Rect) {
        let r = CornerRadius::same(14);
        painter.rect_filled(rect.translate(vec2(4.0, 5.0)), r, alpha(SHADOW, 140));
        gradient_rounded(painter, rect, PLATE_TOP, PLATE_BOTTOM, 14);
        // a gold frame, a thin one inside it
        painter.rect_stroke(rect, r, Stroke::new(3.0, GOLD), StrokeKind::Inside);
        painter.rect_stroke(rect, r, Stroke::new(1.0, GOLD_HI), StrokeKind::Inside);
        painter.rect_stroke(
            rect.shrink(6.0),
            CornerRadius::same(10),
            Stroke::new(1.0, alpha(GOLD, 150)),
            StrokeKind::Inside,
        );
        // a gem at each corner and in the middle of the top edge
        for at in [
            rect.left_top() + vec2(10.0, 10.0),
            rect.right_top() + vec2(-10.0, 10.0),
            rect.left_bottom() + vec2(10.0, -10.0),
            rect.right_bottom() + vec2(-10.0, -10.0),
        ] {
            gem(painter, at, 5.0);
        }
        gem(painter, pos2(rect.center().x, rect.top()), 7.0);
    }

    fn section(&self, ui: &mut Ui, text: &str) {
        ui.add_space(4.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let p = ui.painter();
        let mark = pos2(rect.left() + 6.0, rect.center().y);
        sparkle(p, mark, 6.0, GOLD_HI);
        let g = p.layout_no_wrap(text.to_string(), FontId::proportional(18.0), GOLD_HI);
        let x = mark.x + 12.0;
        let end = x + g.size().x + 12.0;
        shadowed(p, pos2(x, rect.center().y - g.size().y / 2.0), &g, GOLD_HI);
        if end + 20.0 < rect.right() {
            p.hline(end..=rect.right(), rect.center().y, Stroke::new(1.0, alpha(GOLD, 150)));
        }
        ui.add_space(4.0);
    }

    fn note(&self, ui: &mut Ui, text: &str) {
        ui.label(RichText::new(text).size(13.5).color(TEXT_DIM));
    }

    fn button(&self, ui: &mut Ui, text: &str) -> Response {
        let g = ui
            .painter()
            .layout_no_wrap(text.to_string(), FontId::proportional(15.0), TEXT);
        let (rect, response) =
            ui.allocate_exact_size(vec2(g.size().x + 36.0, 28.0), Sense::click());
        draw_button(ui, &response, rect, &g, false);
        hand(ui, response)
    }

    fn big_button(&self, ui: &mut Ui, text: &str, size: Vec2, main: bool) -> Response {
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let g = ui.painter().layout_no_wrap(
            text.to_string(),
            FontId::proportional(size.y * 0.5),
            TEXT,
        );
        draw_button(ui, &response, rect, &g, main);
        hand(ui, response)
    }

    fn dialog_title(&self, ui: &mut Ui, text: &str) {
        let g = ui
            .painter()
            .layout_no_wrap(text.to_string(), FontId::proportional(20.0), GOLD_HI);
        let (rect, _) = ui.allocate_exact_size(g.size() + vec2(2.0, 2.0), Sense::hover());
        shadowed(ui.painter(), rect.min, &g, GOLD_HI);
    }

    fn dialog_frame(&self, ctx: &egui::Context) -> Frame {
        Frame::popup(&ctx.global_style())
            .fill(PLATE_BOTTOM)
            .stroke(Stroke::new(2.0, GOLD))
            .corner_radius(10)
            .inner_margin(Margin::same(18))
    }

    fn error_colour(&self) -> Color32 {
        Color32::from_rgb(255, 120, 110)
    }
}

/// A button as the game's: a magenta plaque in a gold frame, the letters pale gold with a dark
/// shadow. `main`: brighter (Play, Yes).
fn draw_button(ui: &Ui, response: &Response, rect: Rect, g: &Arc<Galley>, main: bool) {
    let enabled = ui.is_enabled();
    let hot = response.hovered() && enabled;
    let down = hot && response.is_pointer_button_down_on();
    let face = match (main, hot, down) {
        (_, _, true) => FACE_DOWN,
        (true, false, _) => FACE_HOT,
        (true, true, _) => FACE_DOWN,
        (false, true, _) => FACE_HOT,
        (false, false, _) => FACE,
    };
    let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    let edge = if hot || main { GOLD_HI } else { GOLD };
    let p = ui.painter();
    plaque(p, rect, dim(face), dim(edge), main || hot);
    let at = rect.center() - g.size() / 2.0;
    p.galley_with_override_text_color(at + vec2(1.5, 1.5), g.clone(), dim(SHADOW));
    p.galley_with_override_text_color(at, g.clone(), dim(TEXT));
}

fn hand(ui: &Ui, response: Response) -> Response {
    if ui.is_enabled() {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A plaque: darker at its top and bottom, lighter across the middle, a gold frame; `glow`: a
/// lighter band in the middle as on the game's chosen button.
fn plaque(p: &Painter, rect: Rect, face: Color32, edge: Color32, glow: bool) {
    let r = CornerRadius::same(4);
    let dark = face.gamma_multiply(0.6);
    let mid = if glow { lighter(face, 0.25) } else { face };
    let top = Rect::from_min_max(rect.min, pos2(rect.right(), rect.center().y));
    let bottom = Rect::from_min_max(pos2(rect.left(), rect.center().y), rect.max);
    p.rect_filled(rect, r, dark);
    gradient(p, top.shrink2(vec2(1.5, 0.0)).with_min_y(rect.top() + 1.5), dark, mid);
    gradient(p, bottom.shrink2(vec2(1.5, 0.0)).with_max_y(rect.bottom() - 1.5), mid, dark);
    p.rect_stroke(rect, r, Stroke::new(2.0, edge), StrokeKind::Inside);
    p.rect_stroke(rect.shrink(2.0), r, Stroke::new(1.0, alpha(SHADOW, 120)), StrokeKind::Inside);
}

/// Text with a dark shadow below and right of it.
fn shadowed(p: &Painter, at: Pos2, g: &Arc<Galley>, colour: Color32) {
    p.galley_with_override_text_color(at + vec2(1.5, 1.5), g.clone(), SHADOW);
    p.galley_with_override_text_color(at, g.clone(), colour);
}

/// A rectangle from one colour at its top to another at its bottom.
fn gradient(p: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

/// As `gradient`, with rounded corners: horizontal strips, each as wide as the rounding allows.
fn gradient_rounded(p: &Painter, rect: Rect, top: Color32, bottom: Color32, radius: u8) {
    let r = radius as f32;
    let strips = (rect.height() / 2.0).ceil() as usize;
    let mut mesh = egui::Mesh::default();
    for i in 0..=strips {
        let y = rect.top() + rect.height() * i as f32 / strips as f32;
        let t = (y - rect.top()) / rect.height();
        // how far the rounding cuts in at this height
        let d = (r - (y - rect.top())).max((y - rect.bottom()) + r).max(0.0);
        let inset = r - (r * r - d * d).max(0.0).sqrt();
        let c = mix(top, bottom, t);
        mesh.colored_vertex(pos2(rect.left() + inset, y), c);
        mesh.colored_vertex(pos2(rect.right() - inset, y), c);
        if i > 0 {
            let k = (i * 2) as u32;
            mesh.add_triangle(k - 2, k - 1, k + 1);
            mesh.add_triangle(k - 2, k + 1, k);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// A gem: a violet diamond in a gold setting with a highlight.
fn gem(p: &Painter, at: Pos2, r: f32) {
    let diamond = |r: f32| vec![at + vec2(0.0, -r), at + vec2(r, 0.0), at + vec2(0.0, r), at + vec2(-r, 0.0)];
    p.add(Shape::convex_polygon(diamond(r + 2.5), GOLD, Stroke::new(1.0, GOLD_HI)));
    p.add(Shape::convex_polygon(diamond(r), GEM, Stroke::NONE));
    p.circle_filled(at + vec2(-r * 0.3, -r * 0.3), r * 0.25, alpha(Color32::WHITE, 200));
}

/// A four-pointed sparkle.
fn sparkle(p: &Painter, at: Pos2, s: f32, colour: Color32) {
    let k = s * 0.28;
    let points = vec![
        at + vec2(0.0, -s),
        at + vec2(k, -k),
        at + vec2(s, 0.0),
        at + vec2(k, k),
        at + vec2(0.0, s),
        at + vec2(-k, k),
        at + vec2(-s, 0.0),
        at + vec2(-k, -k),
    ];
    // not convex: drawn as four triangles around the middle
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(at, colour);
    for q in &points {
        mesh.colored_vertex(*q, colour);
    }
    for i in 0..8u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 8);
    }
    p.add(Shape::mesh(mesh));
}

/// The points of a spiral of two turns out to radius `r`; `turn` its direction (1 or -1).
fn spiral(c: Pos2, r: f32, turn: f32) -> Vec<Pos2> {
    (0..=96)
        .map(|i| {
            let t = i as f32 / 96.0;
            let a = turn * t * 2.0 * TAU;
            c + r * t * vec2(a.cos(), a.sin())
        })
        .collect()
}

/// 0..1 from a seed (the sparkles stay where they are).
fn rand(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

fn alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgba_unmultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

fn lighter(c: Color32, t: f32) -> Color32 {
    mix(c, Color32::WHITE, t)
}

/// The window's icon: a gold "!" on a plum disc in a gold ring.
pub fn icon() -> egui::IconData {
    const N: usize = 64;
    let mut rgba = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5 - 32.0, y as f32 + 0.5 - 32.0);
            let d = (fx * fx + fy * fy).sqrt();
            // the "!": a bar narrowing downwards, a dot below it
            let bar = fy > -22.0 && fy < 6.0 && fx.abs() < 6.0 - (fy + 22.0) * 0.1;
            let dot = (fx * fx + (fy - 16.0) * (fy - 16.0)).sqrt() < 5.0;
            let px = if bar || dot {
                TITLE
            } else if d < 27.0 {
                mix(PLUM_TOP, PLUM_BOTTOM, (fy + 27.0) / 54.0)
            } else if d < 31.5 {
                GOLD
            } else {
                Color32::TRANSPARENT
            };
            rgba[(y * N + x) * 4..][..4].copy_from_slice(&px.to_array());
        }
    }
    egui::IconData {
        rgba,
        width: N as u32,
        height: N as u32,
    }
}
