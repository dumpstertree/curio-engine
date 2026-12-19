use serde::Serialize;

/// How strongly the world bends away from the camera; the drop at a distance `d` along an axis is `strength * d * d`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WorldCurvatureSettings {
    /// Bend along the world x axis, in world units of drop per squared unit of distance; negative bends it up.
    pub strength_x: f32,
    /// Bend along the world z axis, same units as `strength_x`.
    pub strength_z: f32,
}
impl Default for WorldCurvatureSettings {
    fn default() -> Self {
        WorldCurvatureSettings { strength_x: 0.01, strength_z: 0.01 }
    }
}
