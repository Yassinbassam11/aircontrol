//! Draws every on-screen element into plain RGBA images. No OS calls, so the
//! same pictures can be checked in tests and reused on other systems.
mod text;

use ac_core::{gesture::Gesture, hand::P2, HandFrame, Rect};
use ac_keyboard::{Action, Snapshot};
pub use text::Text;
pub use tiny_skia::Pixmap;
use tiny_skia::*;

fn rgba(hex: u32, a: f32) -> Color {
    let c = |s: u32| ((hex >> s) & 255) as f32 / 255.0;
    Color::from_rgba(c(16), c(8), c(0), a).unwrap_or(Color::BLACK)
}
fn paint(hex: u32, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgba(hex, a));
    p.anti_alias = true;
    p
}

const BG: u32 = 0x15181e;
const KEY: u32 = 0x2b303a;
const KEY_ALT: u32 = 0x20242c;
const INK: u32 = 0xf2f4f7;
const DIM: u32 = 0xa3abb8;
const ACCENT: u32 = 0x3ddc97;
const WARN: u32 = 0xffb454;

fn round_rect(r: Rect, rad: f32) -> Option<Path> {
    let rad = rad.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    let k = rad * 0.4477; // distance of the control point from the corner
    let mut p = PathBuilder::new();
    p.move_to(x + rad, y);
    p.line_to(x + w - rad, y);
    p.cubic_to(x + w - k, y, x + w, y + k, x + w, y + rad);
    p.line_to(x + w, y + h - rad);
    p.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - rad, y + h);
    p.line_to(x + rad, y + h);
    p.cubic_to(x + k, y + h, x, y + h - k, x, y + h - rad);
    p.line_to(x, y + rad);
    p.cubic_to(x, y + k, x + k, y, x + rad, y);
    p.close();
    p.finish()
}
fn fill(pm: &mut Pixmap, path: Option<Path>, p: &Paint) {
    if let Some(path) = path {
        pm.fill_path(&path, p, FillRule::Winding, Transform::identity(), None);
    }
}
fn stroke(pm: &mut Pixmap, path: Option<Path>, p: &Paint, w: f32) {
    if let Some(path) = path {
        let s = Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        pm.stroke_path(&path, p, &s, Transform::identity(), None);
    }
}
fn arc(cx: f32, cy: f32, r: f32, frac: f32) -> Option<Path> {
    let n = (48.0 * frac).ceil().max(1.0) as i32;
    let mut b = PathBuilder::new();
    for i in 0..=n {
        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * frac * i as f32 / n as f32;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            b.move_to(x, y)
        } else {
            b.line_to(x, y)
        }
    }
    b.finish()
}

/// Space around the keys, in key units.
pub const PAD: f32 = 0.18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PillButton {
    Power,
    Keyboard,
    Camera,
}

/// Status bar geometry for a UI scale of 1 (1080p).
pub fn pill_size(s: f32) -> (f32, f32) {
    (250.0 * s, 46.0 * s)
}
pub fn pill_buttons(s: f32) -> [(PillButton, Rect); 3] {
    let b = |i: f32| Rect::new((112.0 + 46.0 * i) * s, 3.0 * s, 42.0 * s, 40.0 * s);
    [(PillButton::Keyboard, b(0.0)), (PillButton::Camera, b(1.0)), (PillButton::Power, b(2.0))]
}

#[derive(Clone, Debug, PartialEq)]
pub struct PillView {
    pub on: bool,
    pub hand: bool,
    pub keyboard: bool,
    pub camera: bool,
    pub hover: Option<PillButton>,
    /// Problem or instruction shown instead of the status.
    pub message: Option<String>,
}

#[derive(PartialEq)]
struct BoardKey(ac_keyboard::Lang, bool, bool, bool, Vec<String>, u32);

pub struct Painter {
    text: Text,
    board: Option<(BoardKey, Pixmap)>,
}

impl Default for Painter {
    fn default() -> Self {
        Self::new()
    }
}

impl Painter {
    pub fn new() -> Self {
        Self { text: Text::new(), board: None }
    }

    /// `unit` is the size of one key in pixels.
    pub fn keyboard(&mut self, kb: &Snapshot, unit: f32, pointer: Option<P2>, pinch: f32) -> Option<Pixmap> {
        let key = BoardKey(kb.lang, kb.layer == ac_keyboard::Layer::Symbols, kb.shift, kb.private, kb.suggestions.clone(), unit.to_bits());
        if self.board.as_ref().is_none_or(|b| b.0 != key) {
            let pm = self.board_base(kb, unit)?;
            self.board = Some((key, pm));
        }
        let mut pm = self.board.as_ref()?.1.clone();
        let at = |p: P2| ((p.x + PAD) * unit, (p.y + PAD) * unit);

        if let Some(st) = kb.stroke.as_ref() {
            if st.swiping {
                let mut b = PathBuilder::new();
                for (i, p) in st.points.iter().enumerate() {
                    let (x, y) = at(*p);
                    if i == 0 {
                        b.move_to(x, y)
                    } else {
                        b.line_to(x, y)
                    }
                }
                stroke(&mut pm, b.finish(), &paint(ACCENT, 0.75), unit * 0.11);
            }
        }
        if let Some(p) = pointer {
            let swiping = kb.stroke.as_ref().is_some_and(|s| s.swiping);
            if let (Some(i), false) = (kb.layout.hit(p), swiping) {
                let k = &kb.layout.keys[i];
                let r = key_rect(k.rect, unit);
                fill(&mut pm, round_rect(r, unit * 0.12), &paint(ACCENT, 0.16 + 0.35 * pinch));
                stroke(&mut pm, round_rect(r, unit * 0.12), &paint(ACCENT, 1.0), unit * 0.035);
            }
            let (x, y) = at(p);
            fill(&mut pm, PathBuilder::from_circle(x, y, unit * (0.11 - 0.04 * pinch)), &paint(0x000000, 0.45));
            fill(&mut pm, PathBuilder::from_circle(x, y, unit * (0.085 - 0.04 * pinch)), &paint(ACCENT, 1.0));
        }
        Some(pm)
    }

    fn board_base(&mut self, kb: &Snapshot, unit: f32) -> Option<Pixmap> {
        let l = &kb.layout;
        let (w, h) = ((l.width + 2.0 * PAD) * unit, (l.height + 2.0 * PAD) * unit);
        let mut pm = Pixmap::new(w.ceil() as u32, h.ceil() as u32)?;
        fill(&mut pm, round_rect(Rect::new(0.0, 0.0, w, h), unit * 0.25), &paint(BG, 0.93));
        for k in &l.keys {
            let r = key_rect(k.rect, unit);
            let suggestion = if let Action::Suggest(i) = k.action { Some(i) } else { None };
            let label = match (k.action, suggestion) {
                (_, Some(i)) => kb.suggestions.get(i).cloned().unwrap_or_default(),
                (Action::Char(c), _) if kb.shift => c.to_uppercase().collect(),
                (Action::Space, _) => match (kb.private, kb.lang) {
                    (true, _) => "Password: tap only".into(),
                    (_, ac_keyboard::Lang::En) => "English".into(),
                    _ => "العربية".into(),
                },
                _ => k.label.clone(),
            };
            if suggestion.is_some() && label.is_empty() {
                continue;
            }
            let active = k.action == Action::Shift && kb.shift;
            let (bg, ink) = match k.action {
                _ if active => (ACCENT, BG),
                Action::Char(_) => (KEY, INK),
                Action::Space => (KEY, DIM),
                _ => (KEY_ALT, INK),
            };
            fill(&mut pm, round_rect(r, unit * 0.12), &paint(bg, 1.0));
            if draw_icon(&mut pm, k.action, r, unit, ink) {
                continue;
            }
            let size = match k.action {
                Action::Char(_) => 0.46,
                Action::Suggest(_) => 0.36,
                Action::Space => 0.24,
                _ => 0.29,
            };
            self.text.centered(&mut pm, &label, size * unit, r, rgba(ink, 1.0));
        }
        Some(pm)
    }

    /// Ring that follows the pointer. The image is square, centred on the pointer.
    pub fn ring(&mut self, scale: f32, pinch: f32, gesture: Gesture, toggle: f32, on: bool) -> Option<Pixmap> {
        let n = (76.0 * scale).ceil();
        let c = n / 2.0;
        let mut pm = Pixmap::new(n as u32, n as u32)?;
        if on {
            let color = match gesture {
                Gesture::Fist => DIM,
                Gesture::Scroll => 0x5ab0ff,
                Gesture::PinchMiddle => WARN,
                _ => ACCENT,
            };
            let r = (21.0 - 12.0 * pinch) * scale;
            let ring = PathBuilder::from_circle(c, c, r);
            stroke(&mut pm, ring.clone(), &paint(0x000000, 0.45), 5.0 * scale);
            stroke(&mut pm, ring, &paint(color, 1.0), (2.2 + 1.6 * pinch) * scale);
            if gesture == Gesture::Scroll {
                for s in [-1.0, 1.0] {
                    let mut b = PathBuilder::new();
                    b.move_to(c - 5.0 * scale, c + s * 6.0 * scale);
                    b.line_to(c, c + s * 11.0 * scale);
                    b.line_to(c + 5.0 * scale, c + s * 6.0 * scale);
                    stroke(&mut pm, b.finish(), &paint(color, 1.0), 2.2 * scale);
                }
            }
        }
        if toggle > 0.0 {
            stroke(&mut pm, PathBuilder::from_circle(c, c, 32.0 * scale), &paint(0x000000, 0.5), 7.0 * scale);
            stroke(&mut pm, arc(c, c, 32.0 * scale, toggle), &paint(if on { WARN } else { ACCENT }, 1.0), 4.5 * scale);
        }
        Some(pm)
    }

    /// Outline around the control that a click would hit.
    pub fn highlight(&mut self, w: f32, h: f32, scale: f32) -> Option<Pixmap> {
        let mut pm = Pixmap::new((w + 8.0).ceil().clamp(1.0, 4000.0) as u32, (h + 8.0).ceil().clamp(1.0, 4000.0) as u32)?;
        let r = round_rect(Rect::new(3.0, 3.0, w + 2.0, h + 2.0), 6.0 * scale);
        fill(&mut pm, r.clone(), &paint(ACCENT, 0.12));
        stroke(&mut pm, r.clone(), &paint(0x000000, 0.4), 4.0);
        stroke(&mut pm, r, &paint(ACCENT, 1.0), 2.0);
        Some(pm)
    }

    pub fn pill(&mut self, v: &PillView, s: f32) -> Option<Pixmap> {
        let (w, h) = pill_size(s);
        let extra = if v.message.is_some() { 44.0 * s } else { 0.0 };
        let wide = if extra > 0.0 { 470.0 * s } else { w };
        let mut pm = Pixmap::new(wide.ceil() as u32, (h + extra).ceil() as u32)?;
        if let Some(m) = &v.message {
            fill(&mut pm, round_rect(Rect::new(0.0, 0.0, wide, 38.0 * s), 10.0 * s), &paint(BG, 0.95));
            self.text.centered(&mut pm, m, 15.0 * s, Rect::new(8.0 * s, 0.0, wide - 16.0 * s, 38.0 * s), rgba(WARN, 1.0));
        }
        // The bar itself sits at the bottom right of the image.
        let (ox, oy) = (wide - w, extra);
        fill(&mut pm, round_rect(Rect::new(ox, oy, w, h), h / 2.0), &paint(BG, 0.93));
        let (dot, label) = match (v.on, v.hand) {
            (true, true) => (ACCENT, "On"),
            (true, false) => (WARN, "No hand"),
            _ => (DIM, "Paused"),
        };
        fill(&mut pm, PathBuilder::from_circle(ox + 22.0 * s, oy + h / 2.0, 5.5 * s), &paint(dot, 1.0));
        self.text.left(&mut pm, label, 15.0 * s, Rect::new(ox + 36.0 * s, oy, 76.0 * s, h), rgba(INK, 1.0));
        for (b, r) in pill_buttons(s) {
            let r = Rect::new(r.x + ox, r.y + oy, r.w, r.h);
            let active = match b {
                PillButton::Keyboard => v.keyboard,
                PillButton::Camera => v.camera,
                PillButton::Power => v.on,
            };
            if v.hover == Some(b) {
                stroke(&mut pm, round_rect(r, 14.0 * s), &paint(ACCENT, 1.0), 2.0 * s);
            }
            pill_icon(&mut pm, b, r.center(), s, if active { ACCENT } else { DIM });
        }
        Some(pm)
    }

    /// Mirrored camera view with the tracked hand. `rgb` is `w`×`h`×3.
    pub fn preview(&mut self, rgb: &[u8], w: u32, h: u32, hand: Option<&HandFrame>) -> Option<Pixmap> {
        let mut pm = Pixmap::new(w, h)?;
        for (o, i) in pm.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(rgb.as_chunks::<3>().0) {
            o.copy_from_slice(&[i[0], i[1], i[2], 255]);
        }
        if let Some(hd) = hand {
            let at = |i: usize| (hd.lm[i].x * h as f32, hd.lm[i].y * h as f32);
            const BONES: [(usize, usize); 21] = [
                (0, 1),
                (1, 2),
                (2, 3),
                (3, 4),
                (0, 5),
                (5, 6),
                (6, 7),
                (7, 8),
                (5, 9),
                (9, 10),
                (10, 11),
                (11, 12),
                (9, 13),
                (13, 14),
                (14, 15),
                (15, 16),
                (13, 17),
                (17, 18),
                (18, 19),
                (19, 20),
                (0, 17),
            ];
            for (a, b) in BONES {
                let mut p = PathBuilder::new();
                p.move_to(at(a).0, at(a).1);
                p.line_to(at(b).0, at(b).1);
                stroke(&mut pm, p.finish(), &paint(ACCENT, 0.9), 2.0);
            }
            for i in [4, 8] {
                fill(&mut pm, PathBuilder::from_circle(at(i).0, at(i).1, 4.0), &paint(WARN, 1.0));
            }
        }
        Some(pm)
    }
}

fn key_rect(r: Rect, u: f32) -> Rect {
    let g = 0.045;
    Rect::new((r.x + PAD + g) * u, (r.y + PAD + g) * u, (r.w - 2.0 * g) * u, (r.h - 2.0 * g) * u)
}

/// Icons are drawn, not typed, so they look the same with any installed font.
fn draw_icon(pm: &mut Pixmap, a: Action, r: Rect, u: f32, ink: u32) -> bool {
    let c = r.center();
    let s = u * 0.2;
    let lines: &[&[(f32, f32)]] = match a {
        Action::Backspace => &[
            &[(-1.5, 0.0), (-0.7, -0.9), (1.5, -0.9), (1.5, 0.9), (-0.7, 0.9), (-1.5, 0.0)],
            &[(-0.1, -0.35), (0.7, 0.35)],
            &[(0.7, -0.35), (-0.1, 0.35)],
        ],
        Action::Enter => &[&[(1.2, -0.8), (1.2, 0.3), (-1.1, 0.3)], &[(-0.5, -0.3), (-1.1, 0.3), (-0.5, 0.9)]],
        Action::Shift => &[&[(0.0, -1.1), (1.1, 0.1), (0.5, 0.1), (0.5, 1.0), (-0.5, 1.0), (-0.5, 0.1), (-1.1, 0.1), (0.0, -1.1)]],
        Action::Left => &[&[(1.0, 0.0), (-1.0, 0.0)], &[(-0.4, -0.6), (-1.0, 0.0), (-0.4, 0.6)]],
        Action::Right => &[&[(-1.0, 0.0), (1.0, 0.0)], &[(0.4, -0.6), (1.0, 0.0), (0.4, 0.6)]],
        Action::Close => &[&[(-0.7, -0.7), (0.7, 0.7)], &[(0.7, -0.7), (-0.7, 0.7)]],
        _ => return false,
    };
    polylines(pm, lines, c, s, ink, u * 0.045);
    true
}

fn polylines(pm: &mut Pixmap, lines: &[&[(f32, f32)]], c: P2, s: f32, ink: u32, w: f32) {
    for l in lines {
        let mut b = PathBuilder::new();
        for (i, (x, y)) in l.iter().enumerate() {
            let (x, y) = (c.x + x * s, c.y + y * s);
            if i == 0 {
                b.move_to(x, y)
            } else {
                b.line_to(x, y)
            }
        }
        stroke(pm, b.finish(), &paint(ink, 1.0), w);
    }
}

fn pill_icon(pm: &mut Pixmap, b: PillButton, c: P2, s: f32, ink: u32) {
    match b {
        PillButton::Power => {
            polylines(pm, &[&[(0.0, -9.0), (0.0, -1.0)]], c, s, ink, 2.2 * s);
            let mut p = PathBuilder::new();
            for i in 0..=30 {
                let a = (-50.0 + 280.0 * i as f32 / 30.0).to_radians();
                let (x, y) = (c.x + 8.0 * s * a.cos(), c.y + 1.0 * s + 8.0 * s * a.sin());
                if i == 0 {
                    p.move_to(x, y)
                } else {
                    p.line_to(x, y)
                }
            }
            stroke(pm, p.finish(), &paint(ink, 1.0), 2.2 * s);
        }
        PillButton::Keyboard => {
            stroke(pm, round_rect(Rect::new(c.x - 12.0 * s, c.y - 7.5 * s, 24.0 * s, 15.0 * s), 3.0 * s), &paint(ink, 1.0), 2.0 * s);
            for x in [-6.5, -2.2, 2.2, 6.5] {
                fill(pm, PathBuilder::from_circle(c.x + x * s, c.y - 2.5 * s, 1.3 * s), &paint(ink, 1.0));
            }
            polylines(pm, &[&[(-5.0, 3.0), (5.0, 3.0)]], c, s, ink, 2.0 * s);
        }
        PillButton::Camera => {
            stroke(pm, round_rect(Rect::new(c.x - 12.0 * s, c.y - 7.0 * s, 16.0 * s, 14.0 * s), 3.0 * s), &paint(ink, 1.0), 2.0 * s);
            polylines(pm, &[&[(4.5, -1.5), (11.0, -5.5), (11.0, 5.5), (4.5, 1.5)]], c, s, ink, 2.0 * s);
        }
    }
}
