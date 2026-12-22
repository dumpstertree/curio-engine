use serde::Serialize;

/// How screen space global illumination looks: how strong the bounced light is, how far it reaches, and how many neighbours each pixel gathers.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GlobalIlluminationSettings {
    /// Scale of the bounced light: 0 adds nothing, 1 is the intended look, higher exaggerates it.
    pub strength: f32,
    /// World units around each point that bounce light onto it; nothing farther contributes.
    pub radius: f32,
    /// Neighbours gathered per pixel, clamped to 4..=32 by the pass.
    pub samples: u32,
}
impl Default for GlobalIlluminationSettings {
    fn default() -> Self {
        GlobalIlluminationSettings { strength: 1.0, radius: 1.0, samples: 16 }
    }
}
