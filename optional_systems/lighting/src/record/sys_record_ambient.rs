use crate::AmbientLightSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// The ambient light of each seat's 3D pass, read every frame like `SysRecordSun`, so a write shows on the next one.
#[record(name = "Ambient", ownership = RecordScope::Instance)]
pub struct SysRecordAmbient {
    pub settings: AmbientLightSettings,
}
impl RecordOverride for SysRecordAmbient {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "color" => settings.color = value.parse().unwrap_or(settings.color),
            "strength" => settings.strength = value.parse().unwrap_or(settings.strength),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("color", self.settings.color.as_hex()), FieldState::new("strength", self.settings.strength)]
    }
}
