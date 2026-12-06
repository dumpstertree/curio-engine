use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleBillboard {
    /// Faces the camera.
    #[default]
    Camera,
    /// Stretched along its direction of travel, turned to the camera around that line (sparks, rain).
    Velocity,
    /// Lies flat in the world XZ plane (ripples, ground rings).
    Flat,
}
