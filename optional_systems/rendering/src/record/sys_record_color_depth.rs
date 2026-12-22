use crate::ColorDepthSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Colour depth reduction and ordered dither over the finished 3D frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "ColorDepth", ownership = RecordScope::Instance)]
pub struct SysRecordColorDepth {
    pub enabled: bool,
    pub settings: ColorDepthSettings,
}
impl RecordOverride for SysRecordColorDepth {
    fn set_state(&mut self, field: &str, value: &str) {
        let s = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "levels" => s.levels = value.parse().unwrap_or(s.levels),
            "dither_strength" => s.dither_strength = value.parse().unwrap_or(s.dither_strength),
            "dither_scale" => s.dither_scale = value.parse().unwrap_or(s.dither_scale),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        let s = &self.settings;
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("levels", s.levels),
            FieldState::new("dither_strength", s.dither_strength),
            FieldState::new("dither_scale", s.dither_scale),
        ]
    }
}
