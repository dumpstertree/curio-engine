use crate::SunShaftsSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Sun shafts (god rays) through the air, read from the first seat every frame; each seat's air is shadowed by its own sun shadow map,
/// so a seat whose sun casts no shadows gets none.
#[record(name = "SunShafts", ownership = RecordScope::Instance)]
pub struct SysRecordSunShafts {
    pub enabled: bool,
    pub settings: SunShaftsSettings,
}
impl RecordOverride for SysRecordSunShafts {
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "intensity" => settings.intensity = value.parse().unwrap_or(settings.intensity),
            "density" => settings.density = value.parse().unwrap_or(settings.density),
            "anisotropy" => settings.anisotropy = value.parse().unwrap_or(settings.anisotropy),
            "tint" => settings.tint = value.parse().unwrap_or(settings.tint),
            "max_distance" => settings.max_distance = value.parse().unwrap_or(settings.max_distance),
            "steps" => settings.steps = value.parse().unwrap_or(settings.steps),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("intensity", self.settings.intensity),
            FieldState::new("density", self.settings.density),
            FieldState::new("anisotropy", self.settings.anisotropy),
            FieldState::new("tint", self.settings.tint.as_hex()),
            FieldState::new("max_distance", self.settings.max_distance),
            FieldState::new("steps", self.settings.steps),
        ]
    }
}
