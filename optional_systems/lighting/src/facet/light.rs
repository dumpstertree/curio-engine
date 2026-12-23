use curio_core::{Color, FieldState, Vector3};
use facet::facet;
use gameplay::traits::field_override::FieldOverride;

use crate::LightType;

#[facet]
pub struct Light {
    pub light_type: LightType,
    pub direction: Vector3,
    pub color: Color,
    pub radius: f32,
    /// How fast a point light dims with distance (1 = default curve); it always fades to 0 at `radius`.
    pub falloff: f32,
    pub intensity: f32,
    /// A point light that is blocked by geometry; off by default. Only the nearest few get a shadow (`SysRecordPointShadows`).
    pub cast_shadows: bool,
}
impl Light {
    pub fn builder() -> LightBuilder {
        LightBuilder {
            light_type: LightType::Directional,
            // default straight down so a directional light is never a zero-length vector
            direction: Vector3::down(),
            color: Color::white(),
            radius: 5.0,
            falloff: 1.0,
            intensity: 1.0,
            cast_shadows: false,
        }
    }
}
impl FieldOverride for Light {
    fn options(&self, field: &str) -> &'static [&'static str] {
        match field {
            "type" => &["point", "directional"],
            _ => &[],
        }
    }
    fn apply(&mut self, field: &str, value: &str) {
        let value = value.trim();
        match field {
            "type" => {
                if let Some(light_type) = parse_light_type(value) {
                    self.light_type = light_type;
                }
            }
            "direction" => self.direction = value.parse().unwrap_or(self.direction),
            "color" => self.color = value.parse().unwrap_or(self.color),
            // keep the current radius on a bad parse - a radius of 0 breaks point light falloff
            "radius" => self.radius = value.parse().unwrap_or(self.radius),
            // a negative falloff would make lights brighten with distance
            "falloff" => {
                self.falloff = value
                    .parse::<f32>()
                    .map(|f| f.max(0.0))
                    .unwrap_or(self.falloff)
            }
            "intensity" => self.intensity = value.parse().unwrap_or(self.intensity),
            "cast_shadows" => self.cast_shadows = value.parse().unwrap_or(self.cast_shadows),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("type", serialize_light_type(&self.light_type)),
            FieldState::new("direction", self.direction),
            FieldState::new("color", self.color),
            FieldState::new("radius", self.radius),
            FieldState::new("falloff", self.falloff),
            FieldState::new("intensity", self.intensity),
            FieldState::new("cast_shadows", self.cast_shadows),
        ]
    }
}

fn parse_light_type(value: &str) -> Option<LightType> {
    match value.to_ascii_lowercase().as_str() {
        "point" => Some(LightType::Point),
        "directional" => Some(LightType::Directional),
        _ => None,
    }
}
fn serialize_light_type(light_type: &LightType) -> String {
    match light_type {
        LightType::Point => "point".to_string(),
        LightType::Directional => "directional".to_string(),
    }
}

pub struct LightBuilder {
    light_type: LightType,
    direction: Vector3,
    color: Color,
    radius: f32,
    falloff: f32,
    intensity: f32,
    cast_shadows: bool,
}
impl LightBuilder {
    pub fn light_type(mut self, light_type: LightType) -> Self {
        self.light_type = light_type;
        self
    }
    pub fn direction(mut self, direction: Vector3) -> Self {
        self.direction = direction;
        self
    }
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
    pub fn falloff(mut self, falloff: f32) -> Self {
        self.falloff = falloff.max(0.0);
        self
    }
    pub fn intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }
    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }
    pub fn cast_shadows(mut self, cast_shadows: bool) -> Self {
        self.cast_shadows = cast_shadows;
        self
    }
    pub fn build(self) -> Light {
        Light {
            light_type: self.light_type,
            direction: self.direction,
            color: self.color,
            radius: self.radius,
            falloff: self.falloff,
            intensity: self.intensity,
            cast_shadows: self.cast_shadows,
            owner: None,
        }
    }
}
