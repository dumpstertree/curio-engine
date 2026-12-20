/// A mesh's paint volume bounds as painterly.wgsl reads them: object-space min and size, each padded to a vec4.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PaintBoundsUniform {
    pub min: [f32; 4],
    pub size: [f32; 4],
}
