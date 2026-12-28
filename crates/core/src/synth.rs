//! A synthetic hand for tests and demos: known truth, controllable noise.
use crate::hand::{HandFrame, P2, P3};

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// Knuckle position, in image heights.
    pub at: P2,
    /// Palm length, in image heights.
    pub palm: f32,
    /// Extension of index, middle, ring, pinky: 1 straight, 0 folded.
    pub fingers: [f32; 4],
    /// Thumb: 0 open, 1 touching the index tip.
    pub pinch: f32,
    /// 1 touches the middle finger instead.
    pub pinch_middle: f32,
    pub spread: f32,
}

impl Default for Pose {
    fn default() -> Self {
        Self { at: P2::new(0.9, 0.5), palm: 0.2, fingers: [0.85, 0.8, 0.75, 0.7], pinch: 0.0, pinch_middle: 0.0, spread: 0.2 }
    }
}
impl Pose {
    pub const POINT: [f32; 4] = [0.85, 0.8, 0.75, 0.7];
    pub const FIST: [f32; 4] = [0.0, 0.0, 0.0, 0.0];
    pub const SCROLL: [f32; 4] = [1.0, 1.0, 0.0, 0.0];
    pub const OPEN: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
}

/// Small deterministic generator, so tests never flake.
pub struct Rng(pub u64);
impl Rng {
    pub fn uniform(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn normal(&mut self) -> f32 {
        (0..12).map(|_| self.uniform()).sum::<f32>() - 6.0
    }
}

pub fn hand(t: f64, p: &Pose, noise: f32, rng: &mut Rng) -> HandFrame {
    // Built in palm units with the wrist at the origin and fingers along -y.
    let mut l = [P3::default(); 21];
    let v = |x: f32, y: f32, z: f32| P3 { x, y, z };
    let mcp_x = [-0.28, -0.05, 0.16, 0.36];
    let mcp_y = [-0.96, -1.0, -0.95, -0.85];
    let len = [0.8, 0.88, 0.82, 0.64];
    for i in 0..4 {
        let b = 5 + i * 4;
        l[b] = v(mcp_x[i], mcp_y[i], 0.0);
        let e = p.fingers[i];
        let ang = (i as f32 - 1.3) * 0.22 * p.spread;
        // Each joint bends by the same amount: straight at 1, ~95° per joint at 0.
        let (mut bend, mut q) = (0.0, l[b]);
        for (j, bone) in [0.45, 0.30, 0.25].iter().enumerate() {
            bend += (1.0 - e) * if j == 0 { 0.8 } else { 1.75 };
            let s = bone * len[i];
            q = v(q.x + ang.sin() * s * bend.cos(), q.y - ang.cos() * s * bend.cos(), q.z - s * bend.sin());
            l[b + 1 + j] = q;
        }
    }
    l[1] = v(-0.25, -0.2, 0.0);
    l[2] = v(-0.45, -0.45, 0.0);
    let mix = |a: P3, b: P3, k: f32| v(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k, a.z + (b.z - a.z) * k);
    let mut tip = v(-0.8, -0.85, 0.0);
    tip = mix(tip, v(l[8].x - 0.08, l[8].y + 0.10, l[8].z), p.pinch);
    tip = mix(tip, v(l[12].x - 0.08, l[12].y + 0.10, l[12].z), p.pinch_middle);
    l[3] = mix(l[2], tip, 0.6);
    l[4] = tip;
    let mid = l[5].xy().lerp(l[9].xy(), 0.5);
    let mut lm = l;
    let mut world = l;
    for i in 0..21 {
        let n = |r: &mut Rng| r.normal() * noise;
        lm[i] = v((l[i].x - mid.x + n(rng)) * p.palm + p.at.x, (l[i].y - mid.y + n(rng)) * p.palm + p.at.y, l[i].z * p.palm);
        world[i] = v((l[i].x + n(rng)) * 0.095, (l[i].y + n(rng)) * 0.095, (l[i].z + 2.0 * n(rng)) * 0.095);
    }
    HandFrame { t, lm, world, score: 0.98, right: true }
}
