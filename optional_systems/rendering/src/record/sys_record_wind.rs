use crate::WindSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// The scene's wind, read from each seat every frame, so a write shows on the next one. It moves what is drawn with the
/// vegetation shader and nothing else: shadows, culling and the simulation see it standing still.
#[record(name = "Wind", ownership = RecordScope::Instance)]
pub struct SysRecordWind {
    pub settings: WindSettings,
}
impl RecordOverride for SysRecordWind {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        let number = |old: f32| {
            value
                .trim()
                .parse()
                .ok()
                .filter(|x: &f32| x.is_finite())
                .unwrap_or(old)
        };
        match field {
            "direction" => settings.direction = number(settings.direction),
            "strength" => settings.strength = number(settings.strength),
            "speed" => settings.speed = number(settings.speed),
            "gust_size" => settings.gust_size = number(settings.gust_size),
            "gust_strength" => settings.gust_strength = number(settings.gust_strength),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        let settings = &self.settings;
        vec![
            FieldState::new("direction", settings.direction),
            FieldState::new("strength", settings.strength),
            FieldState::new("speed", settings.speed),
            FieldState::new("gust_size", settings.gust_size),
            FieldState::new("gust_strength", settings.gust_strength),
        ]
    }
}
