use crate::DrawCallLight;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

#[record(name = "Lights", ownership = RecordScope::Instance)]
pub struct SysRecordLights {
    pub all_lights: Vec<DrawCallLight>,
    /// Lights the last 3D pass sent to the gpu (the sun not counted), and point lights it culled as outside the camera frustrum.
    pub visible_lights: usize,
    pub culled_lights: usize,
    /// Point lights the last frame gave a shadow, and the shadowed lights whose six faces it had to draw (the rest reused theirs).
    pub shadowed_lights: usize,
    pub shadow_lights_drawn: usize,
}

impl SysRecordLights {
    pub fn default() -> SysRecordLights {
        SysRecordLights {
            all_lights: Vec::new(),
            visible_lights: 0,
            culled_lights: 0,
            shadowed_lights: 0,
            shadow_lights_drawn: 0,
        }
    }
}
impl RecordOverride for SysRecordLights {
    fn set_state(&mut self, _: &str, _: &str) {}
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("lights", &self.all_lights), //
            FieldState::new("visible_lights", self.visible_lights),
            FieldState::new("culled_lights", self.culled_lights),
            FieldState::new("shadowed_lights", self.shadowed_lights),
            FieldState::new("shadow_lights_drawn", self.shadow_lights_drawn),
        ]
    }
}
