pub fn main() {}

use std::rc::Rc;

pub use crate::data::ambient_occlusion_settings::AmbientOcclusionSettings;
pub use crate::data::anti_aliasing_settings::AntiAliasingSettings;
pub use crate::data::bloom_settings::BloomSettings;
pub use crate::data::color_grading_settings::ColorGradingSettings;
pub use crate::data::draw_call::DrawCall;
pub use crate::data::fog_settings::FogSettings;
pub use crate::data::material::Material;
pub use crate::data::material_shader::MaterialShader;
pub use crate::data::mesh::Mesh;
pub use crate::data::mesh_paint::MeshPaint;
pub use crate::data::outline_settings::OutlineSettings;
pub use crate::data::paint_vertex::PaintVertex;
pub use crate::data::paint_volumes::PaintVolumes;
pub use crate::data::painterly_settings::PainterlySettings;
pub use crate::data::render_scale_settings::RenderScaleSettings;
pub use crate::data::tone_mapping_operator::ToneMappingOperator;
pub use crate::data::tone_mapping_settings::ToneMappingSettings;
pub use crate::data::world_curvature_settings::WorldCurvatureSettings;
// pub use crate::facet::renderer_common::RendererCommon;
pub use crate::record::sys_record_ambient_occlusion::SysRecordAmbientOcclusion;
pub use crate::record::sys_record_anti_aliasing::SysRecordAntiAliasing;
pub use crate::record::sys_record_bloom::SysRecordBloom;
pub use crate::record::sys_record_color_grading::SysRecordColorGrading;
pub use crate::record::sys_record_fog::SysRecordFog;
pub use crate::record::sys_record_outline::SysRecordOutline;
pub use crate::record::sys_record_painterly::SysRecordPainterly;
pub use crate::record::sys_record_render_scale::SysRecordRenderScale;
pub use crate::record::sys_record_rendering::SysRecordRendering;
pub use crate::record::sys_record_tone_mapping::SysRecordToneMapping;
pub use crate::record::sys_record_world_curvature::SysRecordWorldCurvature;

pub mod record {
    pub mod sys_record_ambient_occlusion;
    pub mod sys_record_anti_aliasing;
    pub mod sys_record_bloom;
    pub mod sys_record_color_grading;
    pub mod sys_record_fog;
    pub mod sys_record_outline;
    pub mod sys_record_painterly;
    pub mod sys_record_render_scale;
    pub mod sys_record_rendering;
    pub mod sys_record_tone_mapping;
    pub mod sys_record_world_curvature;
}
pub mod data {
    pub mod ambient_occlusion_settings;
    pub mod anti_aliasing_settings;
    pub mod bloom_settings;
    pub mod color_grading_settings;
    pub mod draw_call;
    pub mod fog_settings;
    pub mod material;
    pub mod material_shader;
    pub mod mesh;
    pub mod mesh_paint;
    pub mod outline_settings;
    pub mod paint_bounds_uniform;
    pub mod paint_vertex;
    pub mod paint_volumes;
    pub mod painterly_settings;
    pub mod render_scale_settings;
    pub mod tone_mapping_operator;
    pub mod tone_mapping_settings;
    pub mod world_curvature_settings;
}
pub mod facet {
    pub mod renderer_common;
}

pub trait RenderingAccesor {
    fn rendering(&self) -> Rc<SysRecordRendering>;
}
impl RenderingAccesor for curio_core::Ledger {
    fn rendering(&self) -> Rc<SysRecordRendering> {
        self.read::<SysRecordRendering>()
    }
}
