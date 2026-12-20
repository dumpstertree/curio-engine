use ext_rendering::PainterlySettings;

// PainterlySettings laid out as painterly.wgsl reads it
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PainterlyUniform {
    stroke: [f32; 4],
    fill: [f32; 4],
    light: [f32; 4],
    shadow_tint: [f32; 4],
    light_tint: [f32; 4],
}
impl PainterlyUniform {
    pub fn new(s: &PainterlySettings) -> PainterlyUniform {
        let rgb = |c: curio_core::Color| [c.as_r_01(), c.as_g_01(), c.as_b_01(), 1.0];
        PainterlyUniform {
            stroke: [s.stroke_density, s.stroke_variance, s.direction_offset, s.direction_rotation],
            fill: [s.stretch_amount, s.facet_amount, s.color_smear, s.color_shift],
            light: [s.light_wrap, s.per_stroke_light, 0.0, 0.0],
            shadow_tint: rgb(s.shadow_tint),
            light_tint: rgb(s.light_tint),
        }
    }
}
