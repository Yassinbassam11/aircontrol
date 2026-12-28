use crate::hand::P2;

/// One Euro filter: smooth when slow, responsive when fast.
/// Casiez, Roussel, Vogel, CHI 2012.
#[derive(Clone, Debug)]
pub struct OneEuro {
    min_cutoff: f32,
    beta: f32,
    state: Option<(f64, P2, P2)>, // time, value, derivative
}

fn alpha(cutoff: f32, dt: f32) -> f32 {
    let r = std::f32::consts::TAU * cutoff * dt;
    r / (r + 1.0)
}

impl OneEuro {
    pub fn new(min_cutoff: f32, beta: f32) -> Self {
        Self { min_cutoff, beta, state: None }
    }
    pub fn reset(&mut self) {
        self.state = None;
    }
    pub fn velocity(&self) -> P2 {
        self.state.map(|s| s.2).unwrap_or_default()
    }
    pub fn update(&mut self, t: f64, v: P2) -> P2 {
        let Some((t0, p0, d0)) = self.state else {
            self.state = Some((t, v, P2::default()));
            return v;
        };
        let dt = (t - t0) as f32;
        if dt <= 1e-5 {
            return p0;
        }
        let d = d0.lerp((v - p0) * (1.0 / dt), alpha(3.0, dt));
        let p = p0.lerp(v, alpha(self.min_cutoff + self.beta * d.len(), dt));
        self.state = Some((t, p, d));
        p
    }
}
