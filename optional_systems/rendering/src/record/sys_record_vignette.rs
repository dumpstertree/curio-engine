use crate::VignetteSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Vignette over the tone-mapped 3D frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "Vignette", ownership = RecordScope::Instance)]
pub struct SysRecordVignette {
    pub enabled: bool,
    pub settings: VignetteSettings,
}
impl RecordOverride for SysRecordVignette {
    fn set_state(&mut self, field: &str, value: &str) {
        let s = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "strength" => s.strength = value.parse().unwrap_or(s.strength),
            "radius" => s.radius = value.parse().unwrap_or(s.radius),
            "softness" => s.softness = value.parse().unwrap_or(s.softness),
            "color" => s.color = value.parse().unwrap_or(s.color),
            "roundness" => s.roundness = value.parse().unwrap_or(s.roundness),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        let s = &self.settings;
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("strength", s.strength),
            FieldState::new("radius", s.radius),
            FieldState::new("softness", s.softness),
            FieldState::new("color", s.color.as_hex()),
            FieldState::new("roundness", s.roundness),
        ]
    }
}
