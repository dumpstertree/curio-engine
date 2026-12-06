use serde::{Deserialize, Serialize};

/// Emits `count` particles at once, `time` seconds into each cycle of the effect.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParticleBurst {
    #[serde(default)]
    pub time: f32,
    pub count: u32,
}
impl ParticleBurst {
    pub fn new(time: f32, count: u32) -> ParticleBurst {
        ParticleBurst { time, count }
    }
}
