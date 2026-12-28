use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P2 {
    pub x: f32,
    pub y: f32,
}
impl P2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn dist(self, o: P2) -> f32 {
        (self.x - o.x).hypot(self.y - o.y)
    }
    pub fn lerp(self, o: P2, t: f32) -> P2 {
        P2::new(self.x + (o.x - self.x) * t, self.y + (o.y - self.y) * t)
    }
    pub fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
}
impl std::ops::Add for P2 {
    type Output = P2;
    fn add(self, o: P2) -> P2 {
        P2::new(self.x + o.x, self.y + o.y)
    }
}
impl std::ops::Sub for P2 {
    type Output = P2;
    fn sub(self, o: P2) -> P2 {
        P2::new(self.x - o.x, self.y - o.y)
    }
}
impl std::ops::Mul<f32> for P2 {
    type Output = P2;
    fn mul(self, k: f32) -> P2 {
        P2::new(self.x * k, self.y * k)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct P3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
impl P3 {
    pub fn dist(self, o: P3) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2) + (self.z - o.z).powi(2)).sqrt()
    }
    pub fn xy(self) -> P2 {
        P2::new(self.x, self.y)
    }
}

pub const WRIST: usize = 0;
pub const THUMB_TIP: usize = 4;
pub const INDEX_MCP: usize = 5;
pub const INDEX_TIP: usize = 8;
pub const MIDDLE_MCP: usize = 9;
pub const MIDDLE_TIP: usize = 12;
pub const RING_MCP: usize = 13;
pub const PINKY_MCP: usize = 17;
pub const PINKY_TIP: usize = 20;

/// One tracked hand in one camera frame.
///
/// `lm` is in units of *image height*, already mirrored, so moving the hand to
/// the user's right increases x. `world` is in metres around the hand centre.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HandFrame {
    pub t: f64,
    pub lm: [P3; 21],
    pub world: [P3; 21],
    pub score: f32,
    pub right: bool,
}

/// Scale-free description of the hand pose.
#[derive(Clone, Copy, Debug, Default)]
pub struct Features {
    pub palm: f32,
    /// Average of the index and middle knuckles. Pinching barely moves it.
    pub anchor: P2,
    pub pinch_index: f32,
    pub pinch_middle: f32,
    /// Extension of index, middle, ring, pinky: ~1 straight, ~0.3 folded.
    pub ext: [f32; 4],
    pub spread: f32,
    pub thumb_out: f32,
    pub upright: f32,
}

fn palm2(l: &[P3; 21]) -> f32 {
    // The largest of several bone lengths survives foreshortening best.
    let a = l[WRIST].xy().dist(l[MIDDLE_MCP].xy());
    let b = l[INDEX_MCP].xy().dist(l[PINKY_MCP].xy()) * 1.35;
    let c = l[WRIST].xy().dist(l[INDEX_MCP].xy());
    a.max(b).max(c)
}
fn palm3(l: &[P3; 21]) -> f32 {
    let a = l[WRIST].dist(l[MIDDLE_MCP]);
    let b = l[INDEX_MCP].dist(l[PINKY_MCP]) * 1.35;
    let c = l[WRIST].dist(l[INDEX_MCP]);
    a.max(b).max(c)
}

impl HandFrame {
    pub fn features(&self) -> Features {
        let (l, w) = (&self.lm, &self.world);
        let p2 = palm2(l).max(1e-4);
        let p3 = palm3(w).max(1e-4);
        // The 2D view is precise but blind to depth, the 3D estimate is the reverse.
        let pinch = |tip: usize| 0.6 * l[THUMB_TIP].xy().dist(l[tip].xy()) / p2 + 0.4 * w[THUMB_TIP].dist(w[tip]) / p3;
        let mut ext = [0.0; 4];
        for (i, e) in ext.iter_mut().enumerate() {
            let b = 5 + i * 4;
            let bones = w[b].dist(w[b + 1]) + w[b + 1].dist(w[b + 2]) + w[b + 2].dist(w[b + 3]);
            *e = w[b].dist(w[b + 3]) / bones.max(1e-5);
        }
        let mut spread = 0.0;
        for k in 0..3 {
            spread += w[8 + k * 4].dist(w[12 + k * 4]) / p3;
        }
        let up = l[WRIST].y - l[MIDDLE_TIP].y;
        Features {
            palm: p2,
            anchor: l[INDEX_MCP].xy().lerp(l[MIDDLE_MCP].xy(), 0.5),
            pinch_index: pinch(INDEX_TIP),
            pinch_middle: pinch(MIDDLE_TIP),
            ext,
            spread: spread / 3.0,
            thumb_out: w[THUMB_TIP].dist(w[INDEX_MCP]) / p3,
            upright: up / p2,
        }
    }
}
