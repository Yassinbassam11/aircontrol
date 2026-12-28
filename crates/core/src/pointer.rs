use crate::hand::P2;

/// Relative pointer: hand movement, measured in palm lengths, becomes pixels.
/// Measuring in palms makes it feel the same at any distance from the camera.
#[derive(Clone, Copy, Debug)]
pub struct Gain {
    pub speed: f32,
    pub acceleration: f32,
    /// Screen height / 1080.
    pub screen: f32,
}

impl Gain {
    /// Pixels per palm at a hand speed in palms per second.
    pub fn at(&self, v: f32) -> f32 {
        let slow = 480.0;
        let fast = 480.0 + 900.0 * self.acceleration;
        let x = ((v - 0.6) / 5.0).clamp(0.0, 1.0);
        let s = x * x * (3.0 - 2.0 * x);
        (slow + (fast - slow) * s) * self.speed * self.screen
    }
    /// Constant gain, so that swipe-typing paths keep their shape.
    pub fn linear(&self) -> f32 {
        640.0 * self.speed * self.screen
    }
    pub fn apply(&self, d: P2, v: f32, linear: bool) -> P2 {
        d * if linear { self.linear() } else { self.at(v) }
    }
}
