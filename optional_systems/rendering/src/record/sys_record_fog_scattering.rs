use crate::FogScatteringSettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Light scattering through the fog, read from the first seat every frame; it draws only while `SysRecordFog` is on too.
#[record(name = "FogScattering", ownership = RecordScope::Instance)]
pub struct SysRecordFogScattering {
    pub enabled: bool,
    pub settings: FogScatteringSettings,
}
impl RecordOverride for SysRecordFogScattering {
    fn options(&self, field: &str) -> &'static [&'static str] {
        match field {
            "resolution" => &["Half", "Quarter"],
            _ => &[],
        }
    }
    fn set_state(&mut self, field: &str, value: &str) {
        let settings = &mut self.settings;
        match field {
            "enabled" => self.enabled = value.parse().unwrap_or(self.enabled),
            "intensity" => settings.intensity = value.parse().unwrap_or(settings.intensity),
            "radius" => settings.radius = value.parse().unwrap_or(settings.radius),
            "blur_weight" => settings.blur_weight = value.parse().unwrap_or(settings.blur_weight),
            "tint" => settings.tint = value.parse().unwrap_or(settings.tint),
            "start" => settings.start = value.parse().unwrap_or(settings.start),
            "end" => settings.end = value.parse().unwrap_or(settings.end),
            "resolution" => settings.resolution = value.parse().unwrap_or(settings.resolution),
            "fast_upsample" => settings.fast_upsample = value.parse().unwrap_or(settings.fast_upsample),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("enabled", self.enabled),
            FieldState::new("intensity", self.settings.intensity),
            FieldState::new("radius", self.settings.radius),
            FieldState::new("blur_weight", self.settings.blur_weight),
            FieldState::new("tint", self.settings.tint.as_hex()),
            FieldState::new("start", self.settings.start),
            FieldState::new("end", self.settings.end),
            FieldState::new("resolution", self.settings.resolution),
            FieldState::new("fast_upsample", self.settings.fast_upsample),
        ]
    }
}
