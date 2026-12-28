use serde::{Deserialize, Serialize};

/// Everything the user can tune. Missing fields fall back to defaults, so old
/// settings files keep working.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// "any", "right" or "left".
    pub hand: String,
    /// Pointer speed multiplier.
    pub speed: f32,
    /// Extra speed for quick movements. 0 turns acceleration off.
    pub acceleration: f32,
    pub scroll_speed: f32,
    /// Pinch closes below this and opens above `pinch_open` (palm lengths).
    pub pinch_close: f32,
    pub pinch_open: f32,
    pub right_click: bool,
    pub snapping: bool,
    /// Reach of button snapping, in pixels on a 1080p screen.
    pub snap_radius: f32,
    /// Open palm held still turns control on and off.
    pub palm_toggle: bool,
    /// "en" or "ar": keyboard language at start.
    pub language: String,
    /// Empty picks a real, working camera by itself. Otherwise the camera's name.
    pub camera_name: String,
    pub preview: bool,
    pub threads: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hand: "any".into(),
            speed: 1.0,
            acceleration: 1.0,
            scroll_speed: 1.0,
            pinch_close: 0.27,
            pinch_open: 0.40,
            right_click: true,
            snapping: true,
            snap_radius: 26.0,
            palm_toggle: true,
            language: "en".into(),
            camera_name: String::new(),
            preview: true,
            threads: 4,
        }
    }
}

impl Config {
    /// Pull hand-edited values back into a range that cannot break the app.
    pub fn sanitised(mut self) -> Self {
        let fix = |v: f32, lo: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.speed = fix(self.speed, 0.2, 5.0, 1.0);
        self.acceleration = fix(self.acceleration, 0.0, 3.0, 1.0);
        self.scroll_speed = fix(self.scroll_speed, 0.1, 5.0, 1.0);
        self.pinch_close = fix(self.pinch_close, 0.10, 0.50, 0.27);
        self.pinch_open = fix(self.pinch_open, self.pinch_close + 0.06, 0.80, 0.40).max(self.pinch_close + 0.06);
        self.snap_radius = fix(self.snap_radius, 0.0, 80.0, 26.0);
        self.threads = self.threads.clamp(1, 8);
        self
    }
}
