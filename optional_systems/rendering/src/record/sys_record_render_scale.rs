use crate::RenderScaleSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Resolution of the 3D pass and post-processing, read from the first seat every frame; the UI overlay stays at full resolution.
#[record(name = "RenderScale", ownership = RecordScope::Instance)]
pub struct SysRecordRenderScale {
    pub settings: RenderScaleSettings,
}
impl RecordOverride for SysRecordRenderScale {
    fn set_state(&mut self, field: &str, value: &str) {
        if field == "scale" {
            self.settings.scale = value.parse().unwrap_or(self.settings.scale);
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("scale", self.settings.scale)]
    }
}
