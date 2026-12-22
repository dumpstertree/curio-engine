pub use data::ambient_light_settings::AmbientLightSettings;
pub use data::point_shadow_settings::{MAX_POINT_SHADOWS, PointShadowSettings};
pub use facet::light::Light;
pub use light_uniform::DrawCallLight;
pub use light_uniform::LightSystem;
pub use light_uniform::LightType;
pub use light_uniform::MAX_LIGHTS;
pub use record::sys_record_ambient::SysRecordAmbient;
pub use record::sys_record_lights::SysRecordLights;
pub use record::sys_record_point_shadows::SysRecordPointShadows;
pub use record::sys_record_sun::SysRecordSun;
pub use shadowed_point_lights::shadowed_point_lights;
pub use visible_lights::{visible_light_indices, visible_lights};

pub(crate) mod data {
    pub(crate) mod ambient_light_settings;
    pub(crate) mod point_shadow_settings;
}
pub(crate) mod record {
    pub(crate) mod sys_record_ambient;
    pub(crate) mod sys_record_lights;
    pub(crate) mod sys_record_point_shadows;
    pub(crate) mod sys_record_sun;
}
pub(crate) mod facet {
    pub(crate) mod light;
}

pub(crate) mod habit {
    pub(crate) mod update_lights;
}
pub(crate) mod light_uniform;
pub(crate) mod shadowed_point_lights;
pub(crate) mod visible_lights;
