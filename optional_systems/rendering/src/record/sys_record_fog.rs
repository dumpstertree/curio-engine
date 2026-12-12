use crate::FogSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Distance fog over the 3D frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "Fog", ownership = RecordScope::Instance)]
pub struct SysRecordFog {
    pub enabled: bool,
    pub settings: FogSettings,
}
impl RecordOverride for SysRecordFog {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "color" => settings.color = value.parse().unwrap_or(settings.color),
            "start" => settings.start = value.parse().unwrap_or(settings.start),
            "end" => settings.end = value.parse().unwrap_or(settings.end),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("color", self.settings.color.as_hex()),
            FieldState::new("start", self.settings.start),
            FieldState::new("end", self.settings.end),
        ]
    }
}
