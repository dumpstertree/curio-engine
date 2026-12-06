use curio_core::Vector3;
use serde::{Deserialize, Serialize};

/// One live particle. Position and velocity are in world space, or in the effect's space for `space: local`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Particle {
    pub position: Vector3,
    pub velocity: Vector3,
    pub age: f32,
    pub lifetime: f32,
    pub size: f32,
    /// Radians.
    pub rotation: f32,
    /// Radians per second.
    pub spin: f32,
    pub start_frame: u32,
}
impl Particle {
    /// 0 at birth, 1 at death.
    pub fn life(&self) -> f32 {
        if self.lifetime > 0.0 { (self.age / self.lifetime).clamp(0.0, 1.0) } else { 1.0 }
    }
}
