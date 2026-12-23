use crate::ToneMappingSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Tone mapping over the finished frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "ToneMapping", ownership = RecordScope::Instance)]
pub struct SysRecordToneMapping {
    pub enabled: bool,
    pub settings: ToneMappingSettings,
}
impl RecordOverride for SysRecordToneMapping {
    fn options(&self, field: &str) -> &'static [&'static str] {
        match field {
            "operator" => &["None", "Reinhard", "Aces"],
            _ => &[],
        }
    }
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "operator" => settings.operator = value.parse().unwrap_or(settings.operator),
            "exposure" => settings.exposure = value.parse().unwrap_or(settings.exposure),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("enabled", self.enabled), FieldState::new("operator", self.settings.operator), FieldState::new("exposure", self.settings.exposure)]
    }
}
