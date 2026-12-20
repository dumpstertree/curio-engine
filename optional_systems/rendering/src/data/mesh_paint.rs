use crate::data::{mesh::Vertex, paint_bounds_uniform::PaintBoundsUniform, paint_vertex::PaintVertex, paint_volumes::PaintVolumes};
use curio_core::Services;
use egui_wgpu::wgpu::{
    AddressMode, Buffer, BufferUsages, Extent3d, FilterMode, Origin3d, Sampler, SamplerDescriptor, TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor, TextureViewDimension, util::DeviceExt,
};

/// A mesh's painterly data on the GPU: the stroke vertex stream, the normal and palette-UV volumes, and their bounds.
pub struct MeshPaint {
    pub vertex_buffer: Buffer,
    pub normal_volume: TextureView,
    pub uv_volume: TextureView,
    /// Linear, for the normal volume.
    pub normal_sampler: Sampler,
    /// Nearest, for the UV volume: blending two palette UVs would land on a third colour.
    pub uv_sampler: Sampler,
    /// `PaintBoundsUniform`: the volumes' object-space min and size.
    pub bounds_buffer: Buffer,
}
// built once and never changed, so two are equal only when they are the same one
impl PartialEq for MeshPaint {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl MeshPaint {
    pub fn new(vertices: &[Vertex], indices: &[u32]) -> MeshPaint {
        let s = Services::get();
        let (device, queue) = (s.gpu.device(), s.gpu.queue());
        let paint = PaintVertex::bake(vertices, indices);
        let volumes = PaintVolumes::bake(vertices, indices, PaintVolumes::RESOLUTION);

        // wgpu rejects an empty vertex buffer, and a mesh without vertices still gets drawn with zero indices
        let paint = if paint.is_empty() { vec![PaintVertex { direction: [0.0; 3], stretch: [1.0; 2] }] } else { paint };
        let vertex_buffer = device.create_buffer_init(&egui_wgpu::wgpu::util::BufferInitDescriptor {
            label: Some("Paint Vertex Buffer"),
            contents: bytemuck::cast_slice(&paint),
            usage: BufferUsages::VERTEX,
        });

        let normals: Vec<[i8; 4]> = volumes
            .normals
            .iter()
            .map(|n| [n[0], n[1], n[2], 1.0].map(|x| (x.clamp(-1.0, 1.0) * 127.0).round() as i8))
            .collect();
        let uvs: Vec<[f32; 2]> = volumes.uvs.clone();
        let r = volumes.resolution as u32;
        let volume = |label: &str, format: TextureFormat, texel_bytes: u32, data: &[u8]| -> TextureView {
            let size = Extent3d { width: r, height: r, depth_or_array_layers: r };
            let texture = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D3,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: Origin3d::ZERO,
                    aspect: TextureAspect::All,
                },
                data,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(r * texel_bytes),
                    rows_per_image: Some(r),
                },
                size,
            );
            texture.create_view(&TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D3),
                ..Default::default()
            })
        };
        let normal_volume = volume("Paint Normal Volume", TextureFormat::Rgba8Snorm, 4, bytemuck::cast_slice(&normals));
        let uv_volume = volume("Paint UV Volume", TextureFormat::Rg32Float, 8, bytemuck::cast_slice(&uvs));

        let sampler = |filter: FilterMode| {
            device.create_sampler(&SamplerDescriptor {
                address_mode_u: AddressMode::ClampToEdge,
                address_mode_v: AddressMode::ClampToEdge,
                address_mode_w: AddressMode::ClampToEdge,
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: FilterMode::Nearest,
                ..Default::default()
            })
        };
        let bounds = PaintBoundsUniform {
            min: [volumes.bounds_min[0], volumes.bounds_min[1], volumes.bounds_min[2], 0.0],
            size: [volumes.bounds_size[0], volumes.bounds_size[1], volumes.bounds_size[2], 0.0],
        };
        let bounds_buffer = device.create_buffer_init(&egui_wgpu::wgpu::util::BufferInitDescriptor {
            label: Some("Paint Bounds"),
            contents: bytemuck::cast_slice(&[bounds]),
            usage: BufferUsages::UNIFORM,
        });

        MeshPaint {
            vertex_buffer,
            normal_volume,
            uv_volume,
            normal_sampler: sampler(FilterMode::Linear),
            uv_sampler: sampler(FilterMode::Nearest),
            bounds_buffer,
        }
    }
}
