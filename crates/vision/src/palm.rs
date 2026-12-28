use crate::roi::Roi;

pub const INPUT: usize = 192;

#[derive(Clone, Copy, Debug)]
pub struct Palm {
    pub score: f32,
    /// Normalised to the square input: centre x, centre y, width, height.
    pub bbox: [f32; 4],
    pub kp: [[f32; 2]; 7],
}

/// Anchor centres for the 192×192 detector: 24×24×2 then 12×12×6.
pub fn anchors() -> Vec<[f32; 2]> {
    let mut v = Vec::with_capacity(2016);
    for (n, per) in [(24, 2), (12, 6)] {
        for y in 0..n {
            for x in 0..n {
                for _ in 0..per {
                    v.push([(x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32]);
                }
            }
        }
    }
    v
}

fn iou(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let ov = |ac: f32, aw: f32, bc: f32, bw: f32| ((ac + aw / 2.0).min(bc + bw / 2.0) - (ac - aw / 2.0).max(bc - bw / 2.0)).max(0.0);
    let i = ov(a[0], a[2], b[0], b[2]) * ov(a[1], a[3], b[1], b[3]);
    i / (a[2] * a[3] + b[2] * b[3] - i).max(1e-9)
}

/// Decode raw outputs, then merge overlapping boxes weighted by score.
pub fn decode(raw: &[f32], scores: &[f32], anchors: &[[f32; 2]], min_score: f32) -> Vec<Palm> {
    let mut cand = Vec::new();
    for (i, a) in anchors.iter().enumerate() {
        let score = 1.0 / (1.0 + (-scores[i].clamp(-100.0, 100.0)).exp());
        if score < min_score {
            continue;
        }
        let r = &raw[i * 18..i * 18 + 18];
        let n = INPUT as f32;
        let mut kp = [[0.0; 2]; 7];
        for (k, p) in kp.iter_mut().enumerate() {
            *p = [r[4 + k * 2] / n + a[0], r[5 + k * 2] / n + a[1]];
        }
        cand.push(Palm { score, bbox: [r[0] / n + a[0], r[1] / n + a[1], r[2] / n, r[3] / n], kp });
    }
    cand.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut out = Vec::new();
    while let Some(best) = cand.first().copied() {
        let (same, rest): (Vec<_>, Vec<_>) = cand.into_iter().partition(|c| iou(&c.bbox, &best.bbox) > 0.3);
        cand = rest;
        if same.is_empty() {
            break; // degenerate box, cannot match itself
        }
        let tot: f32 = same.iter().map(|c| c.score).sum();
        let mut m = Palm { score: best.score, bbox: [0.0; 4], kp: [[0.0; 2]; 7] };
        for c in &same {
            let w = c.score / tot;
            for q in 0..4 {
                m.bbox[q] += c.bbox[q] * w;
            }
            for k in 0..7 {
                m.kp[k][0] += c.kp[k][0] * w;
                m.kp[k][1] += c.kp[k][1] * w;
            }
        }
        out.push(m);
    }
    out
}

fn norm_angle(a: f32) -> f32 {
    use std::f32::consts::PI;
    a - 2.0 * PI * ((a + PI) / (2.0 * PI)).floor()
}

/// Rotation that makes the hand point up.
pub fn upright(from: [f32; 2], to: [f32; 2]) -> f32 {
    norm_angle(std::f32::consts::FRAC_PI_2 - (-(to[1] - from[1])).atan2(to[0] - from[0]))
}

/// `side` is the letterboxed square side in pixels, `ox`/`oy` its top-left corner.
pub fn to_roi(p: &Palm, side: f32, ox: f32, oy: f32) -> Roi {
    let angle = upright(p.kp[0], p.kp[2]);
    let (w, h) = (p.bbox[2] * side, p.bbox[3] * side);
    let (s, c) = angle.sin_cos();
    let shift = -0.5 * h;
    Roi { cx: p.bbox[0] * side + ox - shift * s, cy: p.bbox[1] * side + oy + shift * c, size: w.max(h) * 2.6, angle }
}
