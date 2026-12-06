use serde::{Deserialize, Serialize};

/// A value at `t` (0 at birth, 1 at death) in a curve over a particle's life.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParticleCurveKey {
    pub t: f32,
    pub value: f32,
}
impl ParticleCurveKey {
    pub fn new(t: f32, value: f32) -> ParticleCurveKey {
        ParticleCurveKey { t, value }
    }
}
