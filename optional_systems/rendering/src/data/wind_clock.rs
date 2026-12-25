use crate::WindSettings;

// gusts repeat after this many (`square_hash` in `wind.wgsl`), and every sway after this many seconds
const GUSTS: f64 = 1024.0;
const SWAYS: f64 = std::f64::consts::TAU * 100.0;
// a longer wait than this between two frames is a pause and not a gust
const LONGEST: f64 = 0.5;

/// How far the wind has blown. Kept from frame to frame, so changing the wind's speed or way moves on from where it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindClock {
    last: Option<f64>,
    swayed: f64,
    travelled: [f64; 2],
}

impl WindClock {
    /// Blows on to `now`, in seconds.
    pub fn advance(&mut self, now: f64, wind: &WindSettings) {
        let passed = (now - self.last.unwrap_or(now)).clamp(0.0, LONGEST);
        self.last = Some(now);
        self.swayed = (self.swayed + passed) % SWAYS;
        let gusts = passed * wind.speed as f64 / wind.gust_size.max(0.1) as f64;
        if gusts.is_finite() {
            let (x, z) = (wind.direction as f64).to_radians().sin_cos();
            self.travelled = [(self.travelled[0] + x * gusts) % GUSTS, (self.travelled[1] + z * gusts) % GUSTS];
        }
    }

    /// `wind` as the shaders read it, in `Camera` of `lit_common.wgsl`.
    pub fn uniform(&self, wind: &WindSettings) -> [[f32; 4]; 2] {
        let (x, z) = wind.direction.to_radians().sin_cos();
        let strength = if wind.strength.is_finite() && x.is_finite() { wind.strength.max(0.0) } else { 0.0 };
        [[x, z, strength, self.swayed as f32], [self.travelled[0] as f32, self.travelled[1] as f32, 1.0 / wind.gust_size.max(0.1), wind.gust_strength.clamp(0.0, 1.0)]]
    }
}
