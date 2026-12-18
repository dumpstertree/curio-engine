use crate::DrawCall;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

#[record(name = "Rendering", ownership = RecordScope::Instance)]
pub struct SysRecordRendering {
    pub draw_calls: Vec<DrawCall>,
    /// Mesh instances the last 3D pass drew, and those it skipped as outside the camera frustrum.
    pub drawn_instances: usize,
    pub culled_instances: usize,
}
impl RecordOverride for SysRecordRendering {
    fn set_state(&mut self, _: &str, _: &str) {}
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("num_calls", self.draw_calls.len()), FieldState::new("drawn_instances", self.drawn_instances), FieldState::new("culled_instances", self.culled_instances)]
    }
}
