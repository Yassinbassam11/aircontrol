//! Hand tracking: palm detection, then landmarks on a rotated crop that follows
//! the hand. A port of the MediaPipe Hands pipeline onto ONNX Runtime.
mod palm;
mod roi;
mod tracker;

pub use roi::{Crop, Roi};
pub use tracker::{Hand, Tracker, TrackerOptions};

/// Borrowed camera image. `stride` is in bytes.
#[derive(Clone, Copy)]
pub struct Image<'a> {
    pub data: &'a [u8],
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub format: PixelFormat,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PixelFormat {
    Rgb,
    Bgr,
    Bgrx,
}

impl PixelFormat {
    pub fn bytes(self) -> usize {
        if self == PixelFormat::Bgrx {
            4
        } else {
            3
        }
    }
    /// Byte offsets of red, green and blue.
    pub fn offsets(self) -> [usize; 3] {
        if self == PixelFormat::Rgb {
            [0, 1, 2]
        } else {
            [2, 1, 0]
        }
    }
}

impl Image<'_> {
    /// Mean brightness, 0 to 255, from a sparse grid.
    pub fn brightness(&self) -> f32 {
        let (bpp, mut sum, mut n) = (self.format.bytes(), 0u64, 0u64);
        for y in (0..self.height).step_by(16) {
            for x in (0..self.width).step_by(16) {
                sum += self.data[y * self.stride + x * bpp + 1] as u64;
                n += 1;
            }
        }
        sum as f32 / n.max(1) as f32
    }
}

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

/// The loaded ONNX Runtime library. Telemetry is switched off.
#[derive(Clone)]
pub struct Runtime(pub(crate) ort::environment::Environment);

impl Runtime {
    pub fn load(path: &std::path::Path) -> Result<Self> {
        Ok(Self(ort::init_from(path)?.with_telemetry(false).build()?))
    }
}
