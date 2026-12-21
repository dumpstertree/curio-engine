use crate::BloomSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Bloom over the finished frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "Bloom", ownership = RecordScope::Instance)]
pub struct SysRecordBloom {
    pub enabled: bool,
    pub settings: BloomSettings,
}
impl RecordOverride for SysRecordBloom {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "threshold" => settings.threshold = value.parse().unwrap_or(settings.threshold),
            "knee" => settings.knee = value.parse().unwrap_or(settings.knee),
            "intensity" => settings.intensity = value.parse().unwrap_or(settings.intensity),
            "radius" => settings.radius = value.parse().unwrap_or(settings.radius),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("threshold", self.settings.threshold),
            FieldState::new("knee", self.settings.knee),
            FieldState::new("intensity", self.settings.intensity),
            FieldState::new("radius", self.settings.radius),
        ]
    }
}
