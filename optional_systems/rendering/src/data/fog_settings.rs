use curio_core::Color;
use serde::Serialize;

/// Distance fog over the 3D frame; the defaults are the fog the engine drew before it had a record.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct FogSettings {
    /// Colour the far geometry fades into; alpha is ignored.
    pub color: Color,
    /// Distance from the camera, in world units, where the fog starts.
    pub start: f32,
    /// Distance where the fog is full; at or below `start` the fog is a hard step at `start`.
    pub end: f32,
}
impl Default for FogSettings {
    fn default() -> Self {
        FogSettings {
            color: Color::new_01(0.7, 0.8, 0.9, 1.0),
            start: 15.0,
            end: 100.0,
        }
    }
}
