use serde::{Deserialize, Serialize};

/// A colour at `t` (0 at birth, 1 at death) in a particle's colour gradient. `color` is rgba, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParticleColorKey {
    pub t: f32,
    pub color: [f32; 4],
}
impl ParticleColorKey {
    pub fn new(t: f32, color: [f32; 4]) -> ParticleColorKey {
        ParticleColorKey { t, color }
    }
}
