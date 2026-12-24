use crate::cutout_shadows::CutoutShadows;
use crate::shadow_system::SHADOW_SIZE;
use curio_core::{FrustrumPlanes, Matrix4x4, PassCounts, Services, TextureAsset};
use egui_wgpu::wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindingResource, Buffer, BufferDescriptor, BufferUsages, CommandEncoder, Extent3d, IndexFormat, LoadOp, Operations, RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPassTimestampWrites, RenderPipeline, Sampler,
    StoreOp, Texture, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
    util::{BufferInitDescriptor, DeviceExt},
};
use ext_rendering::{DrawCall, Mesh};
use std::collections::HashMap;
use std::sync::Arc;

/// One sun shadow map: its light matrix, depth texture and caster instances, and what it was last drawn with.
pub struct ShadowMap {
    pub buffer: Buffer,
    _depth_texture: Texture,
    pub depth_view: TextureView,
    matrix_bind_group: BindGroup,
    pub sampling_bind_group: BindGroup,
    // caster matrices, reused across draws so a draw allocates nothing once the scene settles
    instance_buffer: Option<(Buffer, usize)>,
    /// The light matrix and caster hash the map was last drawn with; None until its first draw.
    pub contents: Option<(Matrix4x4, u64)>,
    /// Caster instances the last draw wrote, those it skipped as outside the volume, and the instanced draws it issued.
    pub drawn: usize,
    pub culled: usize,
    pub batches: usize,
}

impl ShadowMap {
    pub fn new(light_view_proj: Matrix4x4, matrix_layout: &BindGroupLayout, sampling_layout: &BindGroupLayout, sampler: &Sampler) -> ShadowMap {
        let device = Services::get().gpu.device();
        let buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("shadow camera buffer"),
            contents: bytemuck::bytes_of(&light_view_proj),
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        });
        let depth_texture = device.create_texture(&TextureDescriptor {
            label: Some("shadow depth texture"),
            size: Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Depth32Float,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let depth_view = depth_texture.create_view(&TextureViewDescriptor { aspect: TextureAspect::DepthOnly, ..Default::default() });
        let matrix_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("shadow.matrix.bind_group"),
            layout: matrix_layout,
            entries: &[BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        let sampling_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("shadow.sampling.bind_group"),
            layout: sampling_layout,
            entries: &[
                BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&depth_view),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(sampler),
                },
            ],
        });
        ShadowMap {
            buffer,
            _depth_texture: depth_texture,
            depth_view,
            matrix_bind_group,
            sampling_bind_group,
            instance_buffer: None,
            contents: None,
            drawn: 0,
            culled: 0,
            batches: 0,
        }
    }

    /// Draws the casters from the light at `light_view_proj`, one instanced draw per mesh (and cut out picture), skipping
    /// instances outside its volume. `pipelines` are the solid one and the one cut out by a picture.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, encoder: &mut CommandEncoder, pipelines: (&RenderPipeline, &RenderPipeline), cutout: &mut CutoutShadows, label: &str, light_view_proj: Matrix4x4, casters_hash: u64, draw_calls: &[DrawCall], timestamp_writes: Option<RenderPassTimestampWrites>) {
        let queue = Services::get().gpu.queue();
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&light_view_proj));
        self.contents = Some((light_view_proj, casters_hash));

        // casters sharing a mesh are gathered into one batch, whatever draw call they came from
        let frustrum = FrustrumPlanes::from_view_proj(light_view_proj.model);
        let mut batch_of: HashMap<(*const Mesh, Option<*const TextureAsset>), usize> = HashMap::new();
        let mut batches: Vec<(&Arc<Mesh>, Option<&Arc<TextureAsset>>, Vec<Matrix4x4>)> = Vec::new();
        let mut culled = 0;
        for draw_call in draw_calls.iter().filter(|draw_call| draw_call.cast_shadow) {
            let (bounds_min, bounds_max) = draw_call.mesh.bounds();
            let texture = CutoutShadows::texture_of(draw_call);
            let batch = *batch_of
                .entry((Arc::as_ptr(&draw_call.mesh), texture.map(Arc::as_ptr)))
                .or_insert_with(|| {
                    batches.push((&draw_call.mesh, texture, Vec::new()));
                    batches.len() - 1
                });
            for matrix in &draw_call.matrix {
                if frustrum.intersects_aabb(bounds_min, bounds_max, matrix) {
                    batches[batch].2.push(*matrix);
                } else {
                    culled += 1;
                }
            }
        }
        batches.retain(|(_, _, matrices)| !matrices.is_empty());
        // solid casters first, so the pipeline changes once
        batches.sort_by_key(|(_, texture, _)| texture.is_some());
        for texture in batches.iter().filter_map(|(_, texture, _)| *texture) {
            cutout.prepare(texture);
        }
        let matrices: Vec<Matrix4x4> = batches
            .iter()
            .flat_map(|(_, _, matrices)| matrices.iter().copied())
            .collect();
        self.drawn = matrices.len();
        self.culled = culled;
        self.batches = batches.len();
        self.ensure_instance_buffer(matrices.len());
        if let Some((buffer, _)) = &self.instance_buffer {
            if !matrices.is_empty() {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&matrices));
            }
        }

        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &self.depth_view,
                depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes,
            occlusion_query_set: None,
        });
        let Some((instance_buffer, _)) = &self.instance_buffer else {
            return;
        };
        pass.set_pipeline(pipelines.0);
        pass.set_bind_group(0, &self.matrix_bind_group, &[]);
        let mut offset = 0;
        let mut cut = false;
        for (mesh, texture, matrices) in &batches {
            if let Some(group) = texture.and_then(|x| cutout.group(Arc::as_ptr(x))) {
                if !cut {
                    pass.set_pipeline(pipelines.1);
                    cut = true;
                }
                pass.set_bind_group(1, group, &[]);
            }
            let byte_offset = (offset * std::mem::size_of::<Matrix4x4>()) as u64;
            pass.set_vertex_buffer(0, mesh.get_vertex_buffer_for_device().slice(..));
            pass.set_vertex_buffer(1, instance_buffer.slice(byte_offset..));
            pass.set_index_buffer(mesh.get_index_buffer_for_device().slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..(mesh.indicies.len() as u32), 0, 0..matrices.len() as u32);
            PassCounts::count("shadow", mesh.indicies.len() as u32, matrices.len() as u32);
            offset += matrices.len();
        }
    }

    // grows by powers of two, so a scene whose caster count drifts settles on one buffer
    fn ensure_instance_buffer(&mut self, count: usize) {
        if count == 0
            || self
                .instance_buffer
                .as_ref()
                .is_some_and(|(_, capacity)| *capacity >= count)
        {
            return;
        }
        let capacity = count.next_power_of_two().max(64);
        let buffer = Services::get()
            .gpu
            .device()
            .create_buffer(&BufferDescriptor {
                label: Some("shadow instances"),
                size: (capacity * std::mem::size_of::<Matrix4x4>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        self.instance_buffer = Some((buffer, capacity));
    }
}
