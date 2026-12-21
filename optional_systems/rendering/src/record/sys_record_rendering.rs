use crate::DrawCall;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

#[record(name = "Rendering", ownership = RecordScope::Instance)]
pub struct SysRecordRendering {
    pub draw_calls: Vec<DrawCall>,
    /// Drawn after the opaque draw calls, so it shades only the pixels they leave uncovered.
    pub skybox: Option<DrawCall>,
    /// Mesh instances the last 3D pass drew, and those it skipped as outside the camera frustrum.
    pub drawn_instances: usize,
    pub culled_instances: usize,
    /// Shadow caster instances this seat's shadow map was last drawn with, and those it skipped as outside the map's volume.
    pub shadow_drawn_instances: usize,
    pub shadow_culled_instances: usize,
    /// Instanced draws that shadow map's last draw issued: one per caster mesh.
    pub shadow_batches: usize,
    /// Which of the graphics plugin's shadow maps this seat samples: seats with the same value share one, and 0 is none.
    pub shadow_map: usize,
    /// Whether that map was drawn this frame; false when an unchanged map from an earlier frame was reused.
    pub shadow_map_drawn: bool,
}
impl RecordOverride for SysRecordRendering {
    fn set_state(&mut self, _: &str, _: &str) {}
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("num_calls", self.draw_calls.len()),
            FieldState::new("drawn_instances", self.drawn_instances),
            FieldState::new("culled_instances", self.culled_instances),
            FieldState::new("shadow_drawn_instances", self.shadow_drawn_instances),
            FieldState::new("shadow_culled_instances", self.shadow_culled_instances),
            FieldState::new("shadow_batches", self.shadow_batches),
            FieldState::new("shadow_map", self.shadow_map),
            FieldState::new("shadow_map_drawn", self.shadow_map_drawn),
        ]
    }
}
