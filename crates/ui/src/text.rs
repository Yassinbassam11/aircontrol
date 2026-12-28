use ac_core::Rect;
use cosmic_text::{Attrs, Buffer, Color as CColor, Family, FontSystem, Metrics, Shaping, SwashCache};
use tiny_skia::{Color, Pixmap};

/// Text with full shaping, so Arabic letters join correctly.
pub struct Text {
    fonts: FontSystem,
    cache: SwashCache,
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}

impl Text {
    pub fn new() -> Self {
        Self { fonts: FontSystem::new(), cache: SwashCache::new() }
    }
    pub fn centered(&mut self, pm: &mut Pixmap, s: &str, size: f32, r: Rect, c: Color) {
        self.draw(pm, s, size, r, c, true);
    }
    pub fn left(&mut self, pm: &mut Pixmap, s: &str, size: f32, r: Rect, c: Color) {
        self.draw(pm, s, size, r, c, false);
    }

    fn draw(&mut self, pm: &mut Pixmap, s: &str, mut size: f32, r: Rect, c: Color, center: bool) {
        if s.is_empty() || size < 1.0 {
            return;
        }
        let family = if cfg!(windows) { Family::Name("Segoe UI") } else { Family::SansSerif };
        let attrs = Attrs::new().family(family);
        // Shrink long words instead of cutting them.
        for _ in 0..4 {
            let mut b = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.25));
            b.set_size(None, None);
            b.set_text(s, &attrs, Shaping::Advanced, None);
            b.shape_until_scroll(&mut self.fonts, false);
            let (mut lo, mut hi, mut base) = (f32::MAX, f32::MIN, size);
            for run in b.layout_runs() {
                for g in run.glyphs {
                    lo = lo.min(g.x);
                    hi = hi.max(g.x + g.w);
                }
                base = run.line_y;
            }
            if hi < lo {
                return;
            }
            let w = hi - lo;
            if w > r.w * 0.94 && size > 7.0 {
                size *= (r.w * 0.92 / w).clamp(0.5, 0.97);
                continue;
            }
            let x0 = if center { r.x + (r.w - w) / 2.0 - lo } else { r.x - lo };
            // Centre on the x-height region, which looks right for both scripts.
            let y0 = r.y + r.h / 2.0 + size * 0.34 - base;
            let (pw, ph) = (pm.width() as i32, pm.height() as i32);
            let data = pm.data_mut();
            b.draw(&mut self.fonts, &mut self.cache, CColor::rgb(255, 255, 255), |x, y, gw, gh, col| {
                let a = col.a() as f32 / 255.0 * c.alpha();
                if a <= 0.0 {
                    return;
                }
                for yy in y..y + gh as i32 {
                    for xx in x..x + gw as i32 {
                        let (px, py) = (xx + x0.round() as i32, yy + y0.round() as i32);
                        if px < 0 || py < 0 || px >= pw || py >= ph {
                            continue;
                        }
                        let i = (py * pw + px) as usize * 4;
                        for (k, v) in [c.red(), c.green(), c.blue(), 1.0].into_iter().enumerate() {
                            data[i + k] = (v * a * 255.0 + data[i + k] as f32 * (1.0 - a)).round().min(255.0) as u8;
                        }
                    }
                }
            });
            return;
        }
    }
}
