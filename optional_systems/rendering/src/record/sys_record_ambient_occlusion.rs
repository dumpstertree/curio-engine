use crate::AmbientOcclusionSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Screen space ambient occlusion over the 3D frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "AmbientOcclusion", ownership = RecordScope::Instance)]
pub struct SysRecordAmbientOcclusion {
    pub enabled: bool,
    pub settings: AmbientOcclusionSettings,
}
impl RecordOverride for SysRecordAmbientOcclusion {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "radius" => settings.radius = value.parse().unwrap_or(settings.radius),
            "intensity" => settings.intensity = value.parse().unwrap_or(settings.intensity),
            "bias" => settings.bias = value.parse().unwrap_or(settings.bias),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("radius", self.settings.radius),
            FieldState::new("intensity", self.settings.intensity),
            FieldState::new("bias", self.settings.bias),
        ]
    }
}
