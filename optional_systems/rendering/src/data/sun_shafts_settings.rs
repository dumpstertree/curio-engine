use curio_core::Color;
use serde::Serialize;

/// How sunlit air glows: how bright and thick it is, how much it gathers toward the sun, how far it reaches and how finely it is sampled.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct SunShaftsSettings {
    /// Scales the glow of the lit air.
    pub intensity: f32,
    /// How thick the air is, per world unit: thicker air glows more and fades distant air sooner.
    pub density: f32,
    /// How much the glow gathers toward the sun, from -1 (away from it) through 0 (even) to 1 (all toward it); useful from 0 to 0.8.
    pub anisotropy: f32,
    /// Multiplies the sun's colour in the glow; alpha is ignored.
    pub tint: Color,
    /// How far from the camera the air is sampled, in world units; 0 uses the sun's shadow distance, so every sample can be shadowed.
    pub max_distance: f32,
    /// Samples along each ray (4 to 64): more costs more and shows finer shafts.
    pub steps: u32,
}
impl Default for SunShaftsSettings {
    fn default() -> Self {
        SunShaftsSettings {
            intensity: 0.5,
            density: 0.01,
            anisotropy: 0.5,
            tint: Color::white(),
            max_distance: 0.0,
            steps: 24,
        }
    }
}
