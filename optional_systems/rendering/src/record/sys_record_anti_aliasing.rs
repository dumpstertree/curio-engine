use crate::AntiAliasingSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// FXAA over the finished frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "AntiAliasing", ownership = RecordScope::Instance)]
pub struct SysRecordAntiAliasing {
    pub enabled: bool,
    pub settings: AntiAliasingSettings,
}
impl RecordOverride for SysRecordAntiAliasing {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "edge_threshold" => settings.edge_threshold = value.parse().unwrap_or(settings.edge_threshold),
            "edge_threshold_min" => settings.edge_threshold_min = value.parse().unwrap_or(settings.edge_threshold_min),
            "subpixel" => settings.subpixel = value.parse().unwrap_or(settings.subpixel),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("edge_threshold", self.settings.edge_threshold),
            FieldState::new("edge_threshold_min", self.settings.edge_threshold_min),
            FieldState::new("subpixel", self.settings.subpixel),
        ]
    }
}
