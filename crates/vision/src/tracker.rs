use crate::{palm, Crop, Image, Result, Roi, Runtime};
use ac_core::hand::P3;
use ort::{session::Session, value::TensorRef};
use std::path::Path;

const LM: usize = 224;

#[derive(Clone, Copy, Debug)]
pub struct TrackerOptions {
    pub max_hands: usize,
    pub threads: usize,
    pub min_palm_score: f32,
    pub min_presence: f32,
    /// Stricter check for a hand that was not tracked in the previous frame.
    pub min_new_presence: f32,
}
impl Default for TrackerOptions {
    fn default() -> Self {
        Self { max_hands: 1, threads: 4, min_palm_score: 0.35, min_presence: 0.5, min_new_presence: 0.7 }
    }
}

#[derive(Clone, Debug)]
pub struct Hand {
    /// Image pixels, z on the same scale.
    pub px: [P3; 21],
    pub world: [P3; 21],
    pub presence: f32,
    /// Probability of a right hand when the image is *not* mirrored, as cameras
    /// deliver it. MediaPipe labels the same value "Left", because it assumes a
    /// mirrored selfie. Checked against MediaPipe 0.10.21.
    pub right: f32,
    pub roi: Roi,
}

pub struct Tracker {
    palm: Session,
    land: Session,
    anchors: Vec<[f32; 2]>,
    rois: Vec<Roi>,
    buf_p: Vec<f32>,
    buf_l: Vec<f32>,
    opt: TrackerOptions,
    attempt: usize,
    pub ran_detector: bool,
}

fn session(rt: &Runtime, path: &Path, threads: usize) -> Result<Session> {
    let b = Session::builder(&rt.0)?;
    let b = b.with_intra_threads(threads).map_err(|e| e.to_string())?;
    let b = b.with_inter_threads(1).map_err(|e| e.to_string())?;
    // Spinning threads would keep the CPU busy between frames.
    let mut b = b.with_intra_op_spinning(false).map_err(|e| e.to_string())?;
    Ok(b.commit_from_file(path)?)
}

impl Tracker {
    pub fn new(rt: &Runtime, model_dir: &Path, opt: TrackerOptions) -> Result<Self> {
        Ok(Self {
            palm: session(rt, &model_dir.join("palm_detection.onnx"), opt.threads)?,
            land: session(rt, &model_dir.join("hand_landmark.onnx"), opt.threads)?,
            anchors: palm::anchors(),
            rois: Vec::new(),
            buf_p: vec![0.0; palm::INPUT * palm::INPUT * 3],
            buf_l: vec![0.0; LM * LM * 3],
            opt,
            attempt: 0,
            ran_detector: false,
        })
    }

    pub fn reset(&mut self) {
        self.rois.clear();
    }

    pub fn process(&mut self, img: &Image) -> Result<Vec<Hand>> {
        self.ran_detector = false;
        let known = self.rois.len();
        if self.rois.len() < self.opt.max_hands {
            self.ran_detector = true;
            for r in self.detect(img)? {
                let dup = self.rois.iter().any(|o| (o.cx - r.cx).hypot(o.cy - r.cy) < 0.35 * o.size.max(r.size));
                if !dup && self.rois.len() < self.opt.max_hands {
                    self.rois.push(r);
                }
            }
        }
        let mut hands: Vec<Hand> = Vec::new();
        for (i, roi) in std::mem::take(&mut self.rois).into_iter().enumerate() {
            let need = if i < known { self.opt.min_presence } else { self.opt.min_new_presence };
            if let Some(h) = self.landmarks(img, roi, need)? {
                let next = next_roi(&h.px);
                let dup = self.rois.iter().any(|o| (o.cx - next.cx).hypot(o.cy - next.cy) < 0.25 * o.size);
                if !dup && next.size > 8.0 && next.size.is_finite() {
                    self.rois.push(next);
                    hands.push(h);
                }
            }
        }
        Ok(hands)
    }

    fn detect(&mut self, img: &Image) -> Result<Vec<Roi>> {
        // The detector misses hands that fill the view or are badly lit, so while
        // nothing is found, successive frames try the image shrunk by 1.8 as well.
        let zoom = [1.0, 1.8][self.attempt % 2];
        self.attempt += 1;
        let side = img.width.max(img.height) as f32 * zoom;
        let (cx, cy) = (img.width as f32 / 2.0, img.height as f32 / 2.0);
        Crop::sample(img, &Roi { cx, cy, size: side, angle: 0.0 }, palm::INPUT, &mut self.buf_p);
        let gain = (105.0 / img.brightness().max(1.0)).clamp(1.0, 2.2);
        if gain > 1.05 {
            self.buf_p.iter_mut().for_each(|v| *v = (*v * gain).min(1.0));
        }
        let n = palm::INPUT;
        let input = TensorRef::from_array_view(([1usize, n, n, 3], self.buf_p.as_slice()))?;
        let out = self.palm.run(ort::inputs![input])?;
        let (_, raw) = out[0].try_extract_tensor::<f32>()?;
        let (_, sc) = out[1].try_extract_tensor::<f32>()?;
        let mut palms = palm::decode(raw, sc, &self.anchors, self.opt.min_palm_score);
        // Prefer the biggest hand: it is the one closest to the camera.
        palms.sort_by(|a, b| (b.bbox[2] * b.score).total_cmp(&(a.bbox[2] * a.score)));
        let rois: Vec<Roi> = palms.iter().map(|p| palm::to_roi(p, side, cx - side / 2.0, cy - side / 2.0)).collect();
        if !rois.is_empty() {
            self.attempt -= 1; // this scale works, keep it
        }
        Ok(rois)
    }

    fn landmarks(&mut self, img: &Image, roi: Roi, need: f32) -> Result<Option<Hand>> {
        Crop::sample(img, &roi, LM, &mut self.buf_l);
        let input = TensorRef::from_array_view(([1usize, LM, LM, 3], self.buf_l.as_slice()))?;
        let out = self.land.run(ort::inputs![input])?;
        let presence = out[1].try_extract_tensor::<f32>()?.1[0];
        if presence < need {
            return Ok(None);
        }
        let right = out[2].try_extract_tensor::<f32>()?.1[0];
        let (_, l) = out[0].try_extract_tensor::<f32>()?;
        let (_, w) = out[3].try_extract_tensor::<f32>()?;
        let (s, c) = roi.angle.sin_cos();
        let (mut px, mut world) = ([P3::default(); 21], [P3::default(); 21]);
        for i in 0..21 {
            let (x, y) = roi.to_image(l[i * 3] / LM as f32, l[i * 3 + 1] / LM as f32);
            px[i] = P3 { x, y, z: l[i * 3 + 2] / LM as f32 * roi.size };
            let (x, y) = (w[i * 3], w[i * 3 + 1]);
            world[i] = P3 { x: x * c - y * s, y: x * s + y * c, z: w[i * 3 + 2] };
        }
        Ok(Some(Hand { px, world, presence, right, roi }))
    }
}

/// Where to look in the next frame, from the stable (non-fingertip) landmarks.
fn next_roi(px: &[P3; 21]) -> Roi {
    let m = |a: P3, b: P3| [(a.x + b.x) / 2.0, (a.y + b.y) / 2.0];
    let ir = m(px[6], px[14]);
    let to = [(ir[0] + px[10].x) / 2.0, (ir[1] + px[10].y) / 2.0];
    let angle = palm::upright([px[0].x, px[0].y], to);
    let (s, c) = angle.sin_cos();
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for i in [0, 1, 2, 3, 5, 6, 9, 10, 13, 14, 17, 18] {
        let (x, y) = (px[i].x * c + px[i].y * s, -px[i].x * s + px[i].y * c);
        lo = [lo[0].min(x), lo[1].min(y)];
        hi = [hi[0].max(x), hi[1].max(y)];
    }
    let (w, h) = (hi[0] - lo[0], hi[1] - lo[1]);
    let (u, v) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0 - 0.1 * h);
    Roi { cx: u * c - v * s, cy: u * s + v * c, size: w.max(h) * 2.0, angle }
}
