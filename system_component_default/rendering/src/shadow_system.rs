use curio_core::{FrustrumPlanes, Matrix4x4, Services, Vector3};
use ext_rendering::DrawCall;
use ext_rendering::data::mesh::Vertex;
use std::num::NonZeroU64;

use egui_wgpu::wgpu::{
    AddressMode, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, Buffer, BufferBindingType, BufferDescriptor, BufferUsages, CommandEncoder, CompareFunction, DepthBiasState, Extent3d, FilterMode,
    RenderPipeline, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages, Texture, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView, TextureViewDescriptor, TextureViewDimension,
    util::{self, DeviceExt},
};

pub const SHADOW_SIZE: u32 = 2048;

pub struct ShadowSystem {
    pub shadow_pipeline: RenderPipeline,

    // per-screen resources:
    pub sampling_bind_groups: Vec<BindGroup>, // for main pass sampling per screen
    pub matrix_bind_groups: Vec<BindGroup>,   // for depth pass per screen
    pub buffers: Vec<Buffer>,                 // uniform buffers containing each screen's light view-proj
    pub depth_textures: Vec<Texture>,
    pub depth_views: Vec<TextureView>,
    pub samplers: Vec<Sampler>,
    // shadow caster matrices, reused across frames so the pass allocates nothing per draw call
    instance_buffers: Vec<Option<(Buffer, usize)>>,
    // each screen's shadow map volume: a caster wholly outside it writes no depth, so it is skipped
    light_frustrums: Vec<Option<FrustrumPlanes>>,

    // kept layouts so caller can include the sampling layout in main pipeline creation
    pub bind_group_layout: BindGroupLayout, // sampling layout
    pub light_matrix_bind_group_layout: BindGroupLayout, // matrix layout

                                            // single pipeline / shader reused for all screens
}

// ... earlier imports and constants unchanged ...

impl ShadowSystem {
    /// Create a shadow system for `num_screens` screens. Each screen will get its own shadow map and uniform buffer.
    pub fn new(initial_light_view_proj: Matrix4x4, num_screens: usize) -> Self {
        println!("shadow");
        let s = Services::get();
        let device = s.gpu.device();

        // -------------------------
        // 4) Layout: matrix only (for shadow-pass pipeline)
        // -------------------------
        let matrix_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shadow.matrix.layout"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX, // vertex shader only for depth pass
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(std::mem::size_of::<Matrix4x4>() as u64),
                },
                count: None,
            }],
        });

        // -------------------------
        // 5) Layout: sampling (matrix + shadow_map + sampler) (for main pass)
        // -------------------------
        let sampling_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shadow.sampling.layout"),
            entries: &[
                // 0 = matrix (also needed for sampling shader)
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(std::mem::size_of::<Matrix4x4>() as u64),
                    },
                    count: None,
                },
                // 1 = depth texture (shadow map)
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        multisampled: false,
                        view_dimension: TextureViewDimension::D2,
                        sample_type: TextureSampleType::Depth,
                    },
                    count: None,
                },
                // 2 = comparison sampler
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });

        // -------------------------
        // 6) Shadow pipeline uses matrix_layout only (depth-only)
        // -------------------------
        let shadow_shader = device.create_shader_module(egui_wgpu::wgpu::ShaderModuleDescriptor {
            label: Some("shadow shader"),
            source: egui_wgpu::wgpu::ShaderSource::Wgsl(include_str!("shadow_pass.wgsl").into()),
        });

        let shadow_pipeline_layout = device.create_pipeline_layout(&egui_wgpu::wgpu::PipelineLayoutDescriptor {
            label: Some("shadow pipeline layout"),
            bind_group_layouts: &[&matrix_layout], // IMPORTANT: only matrix layout here
            push_constant_ranges: &[],
        });

        let shadow_pipeline = device.create_render_pipeline(&egui_wgpu::wgpu::RenderPipelineDescriptor {
            label: Some("shadow pipeline"),
            layout: Some(&shadow_pipeline_layout),
            vertex: egui_wgpu::wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), Matrix4x4::desc()],
                compilation_options: Default::default(),
            },
            fragment: None, // depth-only pass
            primitive: egui_wgpu::wgpu::PrimitiveState {
                cull_mode: None, // ensure nothing gets culled
                ..Default::default()
            },
            depth_stencil: Some(egui_wgpu::wgpu::DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: egui_wgpu::wgpu::CompareFunction::LessEqual,
                stencil: egui_wgpu::wgpu::StencilState::default(),
                bias: DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: egui_wgpu::wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Prepare per-screen vectors
        let mut buffers = Vec::with_capacity(num_screens);
        let mut depth_textures = Vec::with_capacity(num_screens);
        let mut depth_views = Vec::with_capacity(num_screens);
        let mut samplers = Vec::with_capacity(num_screens);
        let mut matrix_bind_groups = Vec::with_capacity(num_screens);
        let mut sampling_bind_groups = Vec::with_capacity(num_screens);

        for _ in 0..num_screens {
            // (1) buffer
            let buffer = device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("shadow camera buffer"),
                contents: bytemuck::bytes_of(&initial_light_view_proj),
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            });

            // (2) depth texture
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

            // (3) comparison sampler
            let sampler = device.create_sampler(&SamplerDescriptor {
                label: Some("shadow comparison sampler"),
                address_mode_u: AddressMode::ClampToEdge,
                address_mode_v: AddressMode::ClampToEdge,
                address_mode_w: AddressMode::ClampToEdge,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: FilterMode::Nearest,
                compare: Some(CompareFunction::LessEqual),
                lod_min_clamp: 0.0,
                lod_max_clamp: 100.0,
                ..Default::default()
            });

            // matrix bind group (for shadow pass)
            let matrix_bind_group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("shadow.matrix.bind_group"),
                layout: &matrix_layout,
                entries: &[BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
            });

            // sampling bind group (for main pass)
            let sampling_bind_group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("shadow.sampling.bind_group"),
                layout: &sampling_layout,
                entries: &[
                    BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(&depth_view),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::Sampler(&sampler),
                    },
                ],
            });

            buffers.push(buffer);
            depth_textures.push(depth_texture);
            depth_views.push(depth_view);
            samplers.push(sampler);
            matrix_bind_groups.push(matrix_bind_group);
            sampling_bind_groups.push(sampling_bind_group);
        }

        Self {
            shadow_pipeline,
            sampling_bind_groups,
            matrix_bind_groups,
            buffers,
            depth_textures,
            depth_views,
            samplers,
            instance_buffers: Vec::new(),
            light_frustrums: Vec::new(),
            bind_group_layout: sampling_layout,
            light_matrix_bind_group_layout: matrix_layout,
        }
    }

    /// Ensure the system has resources for at least `num_screens`.
    /// This will allocate additional per-screen resources if needed using `initial_matrix` as initial contents.
    pub fn ensure_screens(&mut self, num_screens: usize, initial_matrix: Matrix4x4) {
        let s: &Services = Services::get();
        let device = s.gpu.device();

        if self.buffers.len() >= num_screens {
            return;
        }

        let matrix_layout = &self.light_matrix_bind_group_layout;
        let sampling_layout = &self.bind_group_layout;

        for _ in self.buffers.len()..num_screens {
            // buffer
            let buffer = device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("shadow camera buffer"),
                contents: bytemuck::bytes_of(&initial_matrix),
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            });

            // depth texture + view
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

            // sampler
            let sampler = device.create_sampler(&SamplerDescriptor {
                label: Some("shadow comparison sampler"),
                address_mode_u: AddressMode::ClampToEdge,
                address_mode_v: AddressMode::ClampToEdge,
                address_mode_w: AddressMode::ClampToEdge,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: FilterMode::Nearest,
                compare: Some(CompareFunction::LessEqual),
                lod_min_clamp: 0.0,
                lod_max_clamp: 100.0,
                ..Default::default()
            });

            // bind groups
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
                        resource: BindingResource::Sampler(&sampler),
                    },
                ],
            });

            self.buffers.push(buffer);
            self.depth_textures.push(depth_texture);
            self.depth_views.push(depth_view);
            self.samplers.push(sampler);
            self.matrix_bind_groups.push(matrix_bind_group);
            self.sampling_bind_groups.push(sampling_bind_group);
        }
    }

    /// Recompute light matrix for a specific screen and write into its buffer.
    pub fn update_for_screen(&mut self, screen_index: usize, direction: &Vector3) {
        let s = Services::get();
        let queue = s.gpu.queue();

        if screen_index >= self.buffers.len() {
            // silently ignore or consider logging; here we early return
            return;
        }

        let target = Vector3::zero();
        let up = Vector3::up();
        let light_pos = direction.clone() * -10.0;

        let light_view = Matrix4x4::look_at(light_pos, target, up);
        let light_proj = Matrix4x4::orthographic_lh_zo(-20.0, 20.0, -20.0, 20.0, 0.1, 200.0);
        let light_view_proj = Matrix4x4::multiply(&light_proj, &light_view);

        queue.write_buffer(&self.buffers[screen_index], 0, bytemuck::bytes_of(&light_view_proj));
        if self.light_frustrums.len() <= screen_index {
            self.light_frustrums.resize(screen_index + 1, None);
        }
        self.light_frustrums[screen_index] = Some(FrustrumPlanes::from_view_proj(light_view_proj.model));
    }

    /// Render depth from the light's perspective for a single screen (screen_index); returns the caster instances (drawn, culled).
    pub fn render_for_screen(&mut self, encoder: &mut CommandEncoder, screen_index: usize, draw_calls: &[DrawCall], timestamp_writes: Option<egui_wgpu::wgpu::RenderPassTimestampWrites>) -> (usize, usize) {
        if screen_index >= self.depth_views.len() {
            // out of range; silently ignore
            return (0, 0);
        }

        let frustrum = self.light_frustrums.get(screen_index).copied().flatten();
        let mut culled = 0;
        let mut casters: Vec<(&DrawCall, usize)> = Vec::new();
        let mut matrices: Vec<Matrix4x4> = Vec::new();
        for draw_call in draw_calls.iter().filter(|draw_call| draw_call.cast_shadow) {
            let (bounds_min, bounds_max) = draw_call.mesh.bounds();
            let before = matrices.len();
            matrices.extend(
                draw_call
                    .matrix
                    .iter()
                    .filter(|m| frustrum.is_none_or(|f| f.intersects_aabb(bounds_min, bounds_max, m))),
            );
            let count = matrices.len() - before;
            culled += draw_call.matrix.len() - count;
            if count > 0 {
                casters.push((draw_call, count));
            }
        }
        let drawn = matrices.len();
        self.ensure_instance_buffer(screen_index, matrices.len());
        let instance_buffer = self.instance_buffers[screen_index]
            .as_ref()
            .map(|(buffer, _)| buffer);
        if let Some(buffer) = instance_buffer {
            if !matrices.is_empty() {
                Services::get()
                    .gpu
                    .queue()
                    .write_buffer(buffer, 0, bytemuck::cast_slice(&matrices));
            }
        }

        let depth_view = &self.depth_views[screen_index];

        let mut shadow_pass = encoder.begin_render_pass(&egui_wgpu::wgpu::RenderPassDescriptor {
            label: Some(&format!("shadow pass screen {}", screen_index)),
            color_attachments: &[],
            depth_stencil_attachment: Some(egui_wgpu::wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(egui_wgpu::wgpu::Operations {
                    load: egui_wgpu::wgpu::LoadOp::Clear(1.0),
                    store: egui_wgpu::wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes,
            occlusion_query_set: None,
        });

        let Some(instance_buffer) = instance_buffer else {
            return (drawn, culled);
        };

        shadow_pass.set_pipeline(&self.shadow_pipeline);

        // bind matrix-only group for this screen (no texture/sampler)
        shadow_pass.set_bind_group(0, &self.matrix_bind_groups[screen_index], &[]);

        let mut offset = 0;
        for (draw_call, count) in casters {
            let mesh = &draw_call.mesh;
            let byte_offset = (offset * std::mem::size_of::<Matrix4x4>()) as u64;

            shadow_pass.set_vertex_buffer(0, mesh.get_vertex_buffer_for_device().slice(..));
            shadow_pass.set_vertex_buffer(1, instance_buffer.slice(byte_offset..));
            shadow_pass.set_index_buffer(mesh.get_index_buffer_for_device().slice(..), egui_wgpu::wgpu::IndexFormat::Uint32);

            // draw
            shadow_pass.draw_indexed(0..(mesh.indicies.len() as u32), 0, 0..count as u32);
            offset += count;
        }
        (drawn, culled)
    }

    // grows by powers of two, so a scene whose caster count drifts settles on one buffer
    fn ensure_instance_buffer(&mut self, screen_index: usize, count: usize) {
        if self.instance_buffers.len() <= screen_index {
            self.instance_buffers.resize_with(screen_index + 1, || None);
        }
        if count == 0
            || self.instance_buffers[screen_index]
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
        self.instance_buffers[screen_index] = Some((buffer, capacity));
    }

    /// Convenience getter: sampling bind group for a screen so main pass can sample correct shadow map for that screen.
    pub fn sampling_bind_group_for(&self, screen_index: usize) -> Option<&BindGroup> {
        self.sampling_bind_groups.get(screen_index)
    }
}
