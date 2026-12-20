use serde::Serialize;

/// How many pixels the 3D pass and post-processing render, as a share of the frame; the last post pass stretches them to full size.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RenderScaleSettings {
    /// 1 is full resolution, 0.75 draws about 44% fewer pixels. Clamped to 0.25..1.
    pub scale: f32,
}
impl RenderScaleSettings {
    pub const MIN: f32 = 0.25;
    /// The scale the frame uses: clamped, and 1 for a value that is not a number.
    pub fn clamped(&self) -> f32 {
        if self.scale.is_nan() { 1.0 } else { self.scale.clamp(Self::MIN, 1.0) }
    }
}
impl Default for RenderScaleSettings {
    fn default() -> Self {
        RenderScaleSettings { scale: 1.0 }
    }
}
