use curio_core::Color;
use serde::Serialize;

/// Light every lit surface gets regardless of the lights around it; the defaults are the ambient the engine drew before it had a record.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct AmbientLightSettings {
    /// Colour of the ambient light; alpha is ignored.
    pub color: Color,
    /// Multiplies the colour; 0 leaves unlit surfaces black.
    pub strength: f32,
}
impl Default for AmbientLightSettings {
    fn default() -> Self {
        AmbientLightSettings { color: Color::white(), strength: 0.1 }
    }
}
