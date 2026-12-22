use curio_core::Color;
use serde::Serialize;

/// How the vignette darkens (or tints) the frame toward its edges; distances run from the frame's middle (0) to its corners (1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct VignetteSettings {
    /// How far the corners move toward `color`, 0 untouched to 1 fully `color`.
    pub strength: f32,
    /// Distance from the middle where the darkening starts; the frame inside it is unchanged.
    pub radius: f32,
    /// Share of the span from `radius` to the corners the darkening ramps over: 0 a hard edge, 1 a ramp all the way to the corners.
    pub softness: f32,
    /// Colour the edges move toward; alpha is ignored.
    pub color: Color,
    /// 1 is a circle in screen pixels, 0 an ellipse that follows the frame's aspect ratio.
    pub roundness: f32,
}
impl Default for VignetteSettings {
    fn default() -> Self {
        VignetteSettings {
            strength: 0.4,
            radius: 0.5,
            softness: 0.6,
            color: Color::black(),
            roundness: 1.0,
        }
    }
}
