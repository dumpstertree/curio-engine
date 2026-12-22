use crate::PointShadowSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// The point light shadow budget of each seat, read every frame, so a write shows on the next one.
#[record(name = "PointShadows", ownership = RecordScope::Instance)]
pub struct SysRecordPointShadows {
    pub settings: PointShadowSettings,
}
impl RecordOverride for SysRecordPointShadows {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        let value = value.trim();
        match field {
            "max_lights" => settings.max_lights = value.parse().unwrap_or(settings.max_lights),
            "resolution" => settings.resolution = value.parse().unwrap_or(settings.resolution),
            "fade_distance" => settings.fade_distance = value.parse().unwrap_or(settings.fade_distance),
            _ => {}
        }
        *settings = settings.clamped();
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("max_lights", self.settings.max_lights), FieldState::new("resolution", self.settings.resolution), FieldState::new("fade_distance", self.settings.fade_distance)]
    }
}
