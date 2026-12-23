use crate::RenderSizeSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// How big the 3D frame and its post effects are drawn before being scaled up under the full-size UI; read from the first seat every frame.
#[record(name = "RenderSize", ownership = RecordScope::Instance)]
pub struct SysRecordRenderSize {
    pub settings: RenderSizeSettings,
}
impl RecordOverride for SysRecordRenderSize {
    fn options(&self, field: &str) -> &'static [&'static str] {
        match field {
            "filter" => &["Nearest", "Linear"],
            _ => &[],
        }
    }
    fn set_state(&mut self, field: &str, value: &str) {
        let s = &mut self.settings;
        match field {
            "scale" => s.scale = value.parse().unwrap_or(s.scale),
            "height" => s.height = value.parse().unwrap_or(s.height),
            "filter" => s.filter = value.parse().unwrap_or(s.filter),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        let s = &self.settings;
        vec![FieldState::new("scale", s.scale), FieldState::new("height", s.height), FieldState::new("filter", s.filter)]
    }
}
