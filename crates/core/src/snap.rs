use crate::hand::P2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, p: P2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.w && p.y < self.y + self.h
    }
    pub fn center(&self) -> P2 {
        P2::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn area(&self) -> f32 {
        self.w * self.h
    }
    /// Nearest point that is safely inside the rectangle, not on its border.
    pub fn nearest_inside(&self, p: P2) -> P2 {
        let (mx, my) = ((self.w * 0.25).min(6.0), (self.h * 0.25).min(6.0));
        P2::new(p.x.clamp(self.x + mx, self.x + self.w - mx), p.y.clamp(self.y + my, self.y + self.h - my))
    }
    pub fn distance(&self, p: P2) -> f32 {
        let dx = (self.x - p.x).max(p.x - self.x - self.w).max(0.0);
        let dy = (self.y - p.y).max(p.y - self.y - self.h).max(0.0);
        dx.hypot(dy)
    }
}

/// Choose the control a click should land on. The visible pointer never jumps:
/// only the click position changes, and the target is highlighted first.
///
/// `sticky` is the target highlighted in the previous frame. It wins near-ties so
/// the highlight does not flicker between neighbours.
pub fn choose(p: P2, targets: &[Rect], radius: f32, sticky: Option<Rect>) -> Option<(Rect, P2)> {
    let mut best: Option<(f32, f32, Rect)> = None;
    for r in targets {
        if r.w < 3.0 || r.h < 3.0 {
            continue;
        }
        let mut d = r.distance(p);
        if d > radius {
            continue;
        }
        if d > 0.0 && sticky == Some(*r) {
            d = (d - radius * 0.2).max(0.01);
        }
        // Inside several nested rectangles the smallest one is the real control.
        let better = match best {
            None => true,
            Some((bd, ba, _)) => d < bd || (d == bd && r.area() < ba),
        };
        if better {
            best = Some((d, r.area(), *r));
        }
    }
    best.map(|(_, _, r)| (r, if r.contains(p) { p } else { r.nearest_inside(p) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snaps_to_nearest_and_respects_radius() {
        let t = [Rect::new(100., 100., 20., 20.), Rect::new(130., 100., 20., 20.)];
        let (r, c) = choose(P2::new(95., 110.), &t, 20., None).unwrap();
        assert_eq!(r, t[0]);
        assert!(r.contains(c));
        assert!(choose(P2::new(40., 110.), &t, 20., None).is_none());
    }
    #[test]
    fn never_moves_a_click_that_is_already_inside() {
        let t = [Rect::new(0., 0., 500., 500.), Rect::new(100., 100., 20., 20.)];
        let p = P2::new(110., 112.);
        assert_eq!(choose(p, &t, 20., None), Some((t[1], p)));
    }
    #[test]
    fn sticky_target_does_not_flicker() {
        let t = [Rect::new(100., 100., 20., 20.), Rect::new(130., 100., 20., 20.)];
        assert_eq!(choose(P2::new(125.5, 110.), &t, 20., Some(t[0])).unwrap().0, t[0]);
        assert_eq!(choose(P2::new(125.5, 110.), &t, 20., None).unwrap().0, t[1]);
    }
}
