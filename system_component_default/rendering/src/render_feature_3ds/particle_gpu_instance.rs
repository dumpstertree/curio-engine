use egui_wgpu::wgpu::{BufferAddress, VertexAttribute, VertexBufferLayout, VertexFormat, VertexStepMode};
use ext_particles::ParticleQuad;

/// A `ParticleQuad` as `particles.wgsl` reads it, one per instance.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ParticleGpuInstance {
    center: [f32; 4],
    axis_x: [f32; 4],
    axis_y: [f32; 4],
    color: [f32; 4],
    uv: [f32; 4],
}
const ATTRIBUTES: [VertexAttribute; 5] = [
    VertexAttribute {
        offset: 0,
        shader_location: 0,
        format: VertexFormat::Float32x4,
    },
    VertexAttribute {
        offset: 16,
        shader_location: 1,
        format: VertexFormat::Float32x4,
    },
    VertexAttribute {
        offset: 32,
        shader_location: 2,
        format: VertexFormat::Float32x4,
    },
    VertexAttribute {
        offset: 48,
        shader_location: 3,
        format: VertexFormat::Float32x4,
    },
    VertexAttribute {
        offset: 64,
        shader_location: 4,
        format: VertexFormat::Float32x4,
    },
];
impl ParticleGpuInstance {
    pub fn new(quad: &ParticleQuad, round: bool) -> ParticleGpuInstance {
        let (c, x, y) = (quad.center, quad.axis_x, quad.axis_y);
        ParticleGpuInstance {
            center: [c.x, c.y, c.z, 1.0],
            axis_x: [x.x, x.y, x.z, if round { 1.0 } else { 0.0 }],
            axis_y: [y.x, y.y, y.z, 0.0],
            color: quad.color,
            uv: quad.uv,
        }
    }
    pub fn desc() -> VertexBufferLayout<'static> {
        VertexBufferLayout {
            array_stride: std::mem::size_of::<ParticleGpuInstance>() as BufferAddress,
            step_mode: VertexStepMode::Instance,
            attributes: &ATTRIBUTES,
        }
    }
}
