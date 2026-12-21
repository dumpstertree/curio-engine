use crate::FogScatteringResolution;
use curio_core::Color;
use serde::Serialize;

/// How fog scatters light: how strongly fogged pixels blur, how wide and soft the blur is, and from what distance it fades in.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FogScatteringSettings {
    /// Scales the fog amount a pixel is blurred by; 1 blurs fully fogged pixels completely.
    pub intensity: f32,
    /// How far the blur spreads, the same share of the screen at any resolution; each 1.0 doubles it (useful from 1 to 7).
    pub radius: f32,
    /// Weight of each coarser blur level against the finer one: above 1 is softer and wider but smears edges, 0 keeps only the finest.
    pub blur_weight: f32,
    /// Multiplies the scattered light; alpha is ignored.
    pub tint: Color,
    /// Distance from the camera, in world units, where scattering starts fading in on top of the fog.
    pub start: f32,
    /// Distance where scattering is full; at or below `start` it is a hard step at `start`, so 0 and 0 follow the fog alone.
    pub end: f32,
    /// The size the blur starts at; `Quarter` is cheaper, `Half` keeps finer detail in the scattered light.
    pub resolution: FogScatteringResolution,
    /// Spreads the blur back over the frame with 4 taps instead of 9: cheaper, and nearly the same.
    pub fast_upsample: bool,
}
impl Default for FogScatteringSettings {
    fn default() -> Self {
        FogScatteringSettings {
            intensity: 1.0,
            radius: 3.5,
            blur_weight: 1.0,
            tint: Color::white(),
            start: 0.0,
            end: 0.0,
            resolution: FogScatteringResolution::Quarter,
            fast_upsample: true,
        }
    }
}
