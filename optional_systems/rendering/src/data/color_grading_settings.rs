use serde::Serialize;

/// A colour grade applied after tone mapping; the defaults leave the frame unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ColorGradingSettings {
    /// Contrast around mid grey: 1 is neutral, above 1 pushes shadows and highlights apart.
    pub contrast: f32,
    /// 0 is greyscale, 1 is neutral, above 1 is more vivid.
    pub saturation: f32,
    /// White balance from -1 (cool, bluer) to 1 (warm, redder).
    pub temperature: f32,
    /// From -1 (greener) to 1 (more magenta).
    pub tint: f32,
    /// Raises the shadows: 0 is neutral.
    pub lift: f32,
    /// Bends the midtones: 1 is neutral, above 1 brightens them.
    pub gamma: f32,
    /// Scales the highlights: 1 is neutral.
    pub gain: f32,
}
impl Default for ColorGradingSettings {
    fn default() -> Self {
        ColorGradingSettings {
            contrast: 1.0,
            saturation: 1.0,
            temperature: 0.0,
            tint: 0.0,
            lift: 0.0,
            gamma: 1.0,
            gain: 1.0,
        }
    }
}
