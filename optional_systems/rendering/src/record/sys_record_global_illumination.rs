use crate::GlobalIlluminationSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Screen space global illumination over the 3D frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "GlobalIllumination", ownership = RecordScope::Instance)]
pub struct SysRecordGlobalIllumination {
    pub enabled: bool,
    pub settings: GlobalIlluminationSettings,
}
impl RecordOverride for SysRecordGlobalIllumination {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "strength" => settings.strength = value.parse().unwrap_or(settings.strength),
            "radius" => settings.radius = value.parse().unwrap_or(settings.radius),
            "samples" => settings.samples = value.parse().unwrap_or(settings.samples),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("strength", self.settings.strength),
            FieldState::new("radius", self.settings.radius),
            FieldState::new("samples", self.settings.samples),
        ]
    }
}
