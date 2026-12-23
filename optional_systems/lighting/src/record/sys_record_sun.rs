use crate::{DrawCallLight, LightType};
use curio_core::{Color, FieldState, RecordOverride, Vector3};
use record::record;

#[record(name = "Sun", ownership = curio_core::RecordScope::Instance)]
pub struct SysRecordSun {
    pub cast_shadows: bool,
    pub direction: Vector3,
    pub color: Color,
    /// How far from the camera the sun's shadows reach; 0 uses the renderer's default.
    pub shadow_distance: f32,
}
impl SysRecordSun {
    pub fn get_draw_call(&self) -> DrawCallLight {
        DrawCallLight {
            light_type: LightType::Directional,
            position: [0.0, 0.0, 0.0],
            direction: [self.direction.x, self.direction.y, self.direction.z],
            color: [self.color.as_r_01(), self.color.as_g_01(), self.color.as_b_01()],
            intensity: 1.0,
            radius: 1.0,
            falloff: 1.0,
            ..Default::default()
        }
    }
}
impl RecordOverride for SysRecordSun {
    fn set_state(&mut self, field: &str, value: &str) {
        match field {
            "cast_shadows" => self.cast_shadows = value.parse().unwrap_or(self.cast_shadows),
            // no direction at all gives the shadow pass nothing to look along
            "direction" => {
                self.direction = value
                    .parse()
                    .ok()
                    .filter(|x| *x != Vector3::zero())
                    .unwrap_or(self.direction)
            }
            "color" => self.color = value.parse().unwrap_or(self.color),
            "shadow_distance" => self.shadow_distance = value.parse().unwrap_or(self.shadow_distance),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("cast_shadows", self.cast_shadows), //
            FieldState::new("direction", self.direction),
            FieldState::new("color", self.color),
            FieldState::new("shadow_distance", self.shadow_distance),
        ]
    }
}
