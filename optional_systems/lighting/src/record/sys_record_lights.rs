use crate::DrawCallLight;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

#[record(name = "Lights", ownership = RecordScope::Instance)]
pub struct SysRecordLights {
    pub all_lights: Vec<DrawCallLight>,
    /// Lights the last 3D pass sent to the gpu (the sun not counted), and point lights it culled as outside the camera frustrum.
    pub visible_lights: usize,
    pub culled_lights: usize,
}

impl SysRecordLights {
    pub fn default() -> SysRecordLights {
        SysRecordLights {
            all_lights: Vec::new(),
            visible_lights: 0,
            culled_lights: 0,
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
        ]
    }
}
