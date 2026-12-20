use crate::PainterlySettings;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// The look of every painterly material, read from the first seat every frame, so a write shows on the next one.
#[record(name = "Painterly", ownership = RecordScope::Instance)]
pub struct SysRecordPainterly {
    pub settings: PainterlySettings,
}
impl RecordOverride for SysRecordPainterly {
    fn set_state(&mut self, field: &str, value: &str) {
        let s = &mut self.settings;
        match field {
            "stroke_density" => s.stroke_density = value.parse().unwrap_or(s.stroke_density),
            "stroke_variance" => s.stroke_variance = value.parse().unwrap_or(s.stroke_variance),
            "direction_offset" => s.direction_offset = value.parse().unwrap_or(s.direction_offset),
            "direction_rotation" => s.direction_rotation = value.parse().unwrap_or(s.direction_rotation),
            "stretch_amount" => s.stretch_amount = value.parse().unwrap_or(s.stretch_amount),
            "facet_amount" => s.facet_amount = value.parse().unwrap_or(s.facet_amount),
            "color_smear" => s.color_smear = value.parse().unwrap_or(s.color_smear),
            "color_shift" => s.color_shift = value.parse().unwrap_or(s.color_shift),
            "light_wrap" => s.light_wrap = value.parse().unwrap_or(s.light_wrap),
            "per_stroke_light" => s.per_stroke_light = value.parse().unwrap_or(s.per_stroke_light),
            "shadow_tint" => s.shadow_tint = value.parse().unwrap_or(s.shadow_tint),
            "light_tint" => s.light_tint = value.parse().unwrap_or(s.light_tint),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        let s = &self.settings;
        vec![
            FieldState::new("stroke_density", s.stroke_density),
            FieldState::new("stroke_variance", s.stroke_variance),
            FieldState::new("direction_offset", s.direction_offset),
            FieldState::new("direction_rotation", s.direction_rotation),
            FieldState::new("stretch_amount", s.stretch_amount),
            FieldState::new("facet_amount", s.facet_amount),
            FieldState::new("color_smear", s.color_smear),
            FieldState::new("color_shift", s.color_shift),
            FieldState::new("light_wrap", s.light_wrap),
            FieldState::new("per_stroke_light", s.per_stroke_light),
            FieldState::new("shadow_tint", s.shadow_tint.as_hex()),
            FieldState::new("light_tint", s.light_tint.as_hex()),
        ]
    }
}
