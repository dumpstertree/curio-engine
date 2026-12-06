use serde::{Deserialize, Serialize};

/// Where particles are born and which way they start moving, in the effect's local space (+Y is up).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParticleShape {
    /// From one point, in every direction.
    #[default]
    Point,
    /// From inside a sphere, outward from its centre.
    Sphere { radius: f32 },
    /// From inside a box of `size`, in every direction.
    Box { size: [f32; 3] },
    /// From a disc of `radius`, upward (+Y) within `angle` degrees of straight up.
    Cone { angle: f32, radius: f32 },
}
