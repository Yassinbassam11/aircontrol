use crate::Image;

/// Rotated square region in image pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct Roi {
    pub cx: f32,
    pub cy: f32,
    pub size: f32,
    pub angle: f32,
}

impl Roi {
    /// Map a point in crop space (0..1) to image pixels.
    pub fn to_image(&self, u: f32, v: f32) -> (f32, f32) {
        let (s, c) = self.angle.sin_cos();
        let (x, y) = ((u - 0.5) * self.size, (v - 0.5) * self.size);
        (self.cx + x * c - y * s, self.cy + x * s + y * c)
    }
}

pub struct Crop;
impl Crop {
    /// Bilinear sample of `roi` into an `n`×`n` RGB float tensor in 0..1.
    /// Pixels outside the image are black. When shrinking a lot, a 2×2 average
    /// is used so thin fingers do not alias.
    pub fn sample(img: &Image, roi: &Roi, n: usize, out: &mut [f32]) {
        debug_assert_eq!(out.len(), n * n * 3);
        let step = roi.size / n as f32;
        let (s, c) = roi.angle.sin_cos();
        let (dx, dy) = (c * step, s * step);
        let off = img.format.offsets();
        let bpp = img.format.bytes();
        let (w, h) = (img.width as i32, img.height as i32);
        let sup = if step > 1.6 { 2 } else { 1 };
        let k = 1.0 / (255.0 * (sup * sup) as f32);
        let px = |x: i32, y: i32| -> [f32; 3] {
            if x < 0 || y < 0 || x >= w || y >= h {
                return [0.0; 3];
            }
            let i = y as usize * img.stride + x as usize * bpp;
            [img.data[i + off[0]] as f32, img.data[i + off[1]] as f32, img.data[i + off[2]] as f32]
        };
        for j in 0..n {
            for i in 0..n {
                let mut acc = [0f32; 3];
                for sj in 0..sup {
                    for si in 0..sup {
                        let u = i as f32 + (si as f32 + 0.5) / sup as f32 - n as f32 * 0.5;
                        let v = j as f32 + (sj as f32 + 0.5) / sup as f32 - n as f32 * 0.5;
                        let x = roi.cx + u * dx - v * dy - 0.5;
                        let y = roi.cy + u * dy + v * dx - 0.5;
                        let (x0, y0) = (x.floor(), y.floor());
                        let (fx, fy) = (x - x0, y - y0);
                        let (x0, y0) = (x0 as i32, y0 as i32);
                        let (a, b) = (px(x0, y0), px(x0 + 1, y0));
                        let (d, e) = (px(x0, y0 + 1), px(x0 + 1, y0 + 1));
                        for q in 0..3 {
                            let top = a[q] + (b[q] - a[q]) * fx;
                            let bot = d[q] + (e[q] - d[q]) * fx;
                            acc[q] += top + (bot - top) * fy;
                        }
                    }
                }
                let o = (j * n + i) * 3;
                out[o] = acc[0] * k;
                out[o + 1] = acc[1] * k;
                out[o + 2] = acc[2] * k;
            }
        }
    }
}
