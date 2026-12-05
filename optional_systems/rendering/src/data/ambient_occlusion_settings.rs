use serde::Serialize;

/// How ambient occlusion looks: how far around a point it looks for occluders, and how dark it gets.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct AmbientOcclusionSettings {
    /// World units around each point searched for occluding geometry.
    pub radius: f32,
    /// Strength of the darkening: 0 leaves the frame untouched, 1 is full occlusion.
    pub intensity: f32,
    /// World units a neighbour must stand in front of a surface to occlude it; hides self-shadowing on flat ground.
    pub bias: f32,
}
impl Default for AmbientOcclusionSettings {
    fn default() -> Self {
        AmbientOcclusionSettings { radius: 0.5, intensity: 1.0, bias: 0.025 }
    }
}
