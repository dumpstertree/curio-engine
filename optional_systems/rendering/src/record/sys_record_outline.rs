use crate::OutlineSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Edge outlines over the 3D frame, read from the first seat every frame, so a write shows on the next one.
#[record(name = "Outline", ownership = RecordScope::Instance)]
pub struct SysRecordOutline {
    pub enabled: bool,
    pub settings: OutlineSettings,
}
impl RecordOverride for SysRecordOutline {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "threshold" => settings.threshold = value.parse().unwrap_or(settings.threshold),
            "color_edge_scale" => settings.color_edge_scale = value.parse().unwrap_or(settings.color_edge_scale),
            "depth_edge_scale" => settings.depth_edge_scale = value.parse().unwrap_or(settings.depth_edge_scale),
            "depth_threshold" => settings.depth_threshold = value.parse().unwrap_or(settings.depth_threshold),
            "darkness" => settings.darkness = value.parse().unwrap_or(settings.darkness),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("threshold", self.settings.threshold),
            FieldState::new("color_edge_scale", self.settings.color_edge_scale),
            FieldState::new("depth_edge_scale", self.settings.depth_edge_scale),
            FieldState::new("depth_threshold", self.settings.depth_threshold),
            FieldState::new("darkness", self.settings.darkness),
        ]
    }
}
