use crate::ColorGradingSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Colour grading over the finished frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "ColorGrading", ownership = RecordScope::Instance)]
pub struct SysRecordColorGrading {
    pub enabled: bool,
    pub settings: ColorGradingSettings,
}
impl RecordOverride for SysRecordColorGrading {
    fn set_state(&mut self, field: &str, value: &str) {
        let s = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "contrast" => s.contrast = value.parse().unwrap_or(s.contrast),
            "saturation" => s.saturation = value.parse().unwrap_or(s.saturation),
            "temperature" => s.temperature = value.parse().unwrap_or(s.temperature),
            "tint" => s.tint = value.parse().unwrap_or(s.tint),
            "lift" => s.lift = value.parse().unwrap_or(s.lift),
            "gamma" => s.gamma = value.parse().unwrap_or(s.gamma),
            "gain" => s.gain = value.parse().unwrap_or(s.gain),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        let s = &self.settings;
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("contrast", s.contrast),
            FieldState::new("saturation", s.saturation),
            FieldState::new("temperature", s.temperature),
            FieldState::new("tint", s.tint),
            FieldState::new("lift", s.lift),
            FieldState::new("gamma", s.gamma),
            FieldState::new("gain", s.gain),
        ]
    }
}
