use crate::WorldCurvatureSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Bends the drawn world down with distance from the camera on x and z, read from each seat every frame.
/// Visual only: lighting, shadows, culling and the simulation still use the flat world.
#[record(name = "WorldCurvature", ownership = RecordScope::Instance)]
pub struct SysRecordWorldCurvature {
    pub enabled: bool,
    pub settings: WorldCurvatureSettings,
}
impl SysRecordWorldCurvature {
    /// The strengths the shaders apply this frame: (x, z), both zero while off.
    pub fn strengths(&self) -> (f32, f32) {
        match self.enabled {
            true => (self.settings.strength_x, self.settings.strength_z),
            false => (0.0, 0.0),
        }
    }
}
impl RecordOverride for SysRecordWorldCurvature {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "strength_x" => settings.strength_x = value.parse().unwrap_or(settings.strength_x),
            "strength_z" => settings.strength_z = value.parse().unwrap_or(settings.strength_z),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("enabled", self.enabled), FieldState::new("strength_x", self.settings.strength_x), FieldState::new("strength_z", self.settings.strength_z)]
    }
}
