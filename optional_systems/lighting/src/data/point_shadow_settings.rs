use serde::Serialize;

/// Most point lights that can hold a shadow at once (`max_lights` is clamped to it).
pub const MAX_POINT_SHADOWS: usize = 8;

/// How point light shadows are budgeted: only the `max_lights` shadow-casting lights nearest the camera get a shadow.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PointShadowSettings {
    /// Shadowed point lights per seat and frame, 0 to `MAX_POINT_SHADOWS`; the rest light unshadowed.
    pub max_lights: usize,
    /// Texels along one edge of each of a light's six cube faces, 16 to 2048.
    pub resolution: u32,
    /// World units over which a light's shadow fades out as the next light over budget comes as near; 0 switches at once.
    pub fade_distance: f32,
}
impl Default for PointShadowSettings {
    fn default() -> Self {
        PointShadowSettings { max_lights: 4, resolution: 256, fade_distance: 2.0 }
    }
}
impl PointShadowSettings {
    /// The settings with every field clamped to what the renderer supports.
    pub fn clamped(&self) -> PointShadowSettings {
        PointShadowSettings {
            max_lights: self.max_lights.min(MAX_POINT_SHADOWS),
            resolution: self.resolution.clamp(16, 2048),
            fade_distance: if self.fade_distance.is_finite() { self.fade_distance.max(0.0) } else { 0.0 },
        }
    }
}
