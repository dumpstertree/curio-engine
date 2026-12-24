use crate::cutout_shadows::CutoutShadows;
use crate::gpu_pass_timer::GpuPassTimer;
use crate::point_shadow_atlas::{POINT_SHADOW_FACE_SIZE, PointShadowAtlas};
use camera::SysRecordCamera;
use curio_core::{FrustrumPlanes, Ledger, Matrix4x4, Services};
use egui_wgpu::wgpu::{
    BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingType, BufferBindingType, CommandEncoder, CompareFunction, DepthBiasState, DepthStencilState, Extent3d, FragmentState, MultisampleState, PipelineLayoutDescriptor, PrimitiveState, RenderPipeline, RenderPipelineDescriptor,
    ShaderModuleDescriptor, ShaderSource, ShaderStages, StencilState, Texture, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor, TextureViewDimension, VertexState,
};
use ext_rendering::{SysRecordRendering, data::mesh::Vertex};
use lighting::{SysRecordLights, SysRecordPointShadows, shadowed_point_lights};
use std::num::NonZeroU64;

/// Point light shadows for every seat: picks each seat's shadowed lights, draws their cube faces into the seat's atlas
/// (reusing faces whose light and casters are unchanged), and writes each light's atlas layer back to `SysRecordLights`.
pub struct PointShadowSystem {
    pipeline: RenderPipeline,
    cutout_pipeline: RenderPipeline,
    face_layout: BindGroupLayout,
    atlases: Vec<Option<PointShadowAtlas>>,
    // bound for seats with no shadowed lights; never sampled, since none of their lights has a layer
    _empty_texture: Texture,
    empty_view: TextureView,
    next_generation: u64,
}

impl PointShadowSystem {
    /// `cutout_layout` is `CutoutShadows::layout`, for casters cut out by their picture.
    pub fn new(cutout_layout: &BindGroupLayout) -> PointShadowSystem {
        let device = Services::get().gpu.device();
        let face_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("point shadow face layout"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(POINT_SHADOW_FACE_SIZE),
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("point shadow shader"),
            source: ShaderSource::Wgsl(include_str!("point_shadow_pass.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("point shadow pipeline layout"),
            bind_group_layouts: &[&face_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("point shadow pipeline"),
            layout: Some(&layout),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), Matrix4x4::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::LessEqual,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let cutout_shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("point shadow cutout shader"),
            source: ShaderSource::Wgsl(include_str!("point_shadow_pass_cutout.wgsl").into()),
        });
        let cutout_pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("point shadow cutout pipeline layout"),
            bind_group_layouts: &[&face_layout, cutout_layout],
            push_constant_ranges: &[],
        });
        let cutout_pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("point shadow cutout pipeline"),
            layout: Some(&cutout_pipeline_layout),
            vertex: VertexState {
                module: &cutout_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), Matrix4x4::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &cutout_shader,
                entry_point: Some("fs_main"),
                targets: &[],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::LessEqual,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let empty_texture = device.create_texture(&TextureDescriptor {
            label: Some("no point shadows"),
            size: Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Depth32Float,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let empty_view = empty_texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            aspect: TextureAspect::DepthOnly,
            ..Default::default()
        });
        PointShadowSystem {
            pipeline,
            cutout_pipeline,
            face_layout,
            atlases: Vec::new(),
            _empty_texture: empty_texture,
            empty_view,
            next_generation: 1,
        }
    }

    /// Shadows the seat's nearest shadow-casting point lights for a view of `width` x `height`, and records the counts.
    pub fn draw_seat(&mut self, encoder: &mut CommandEncoder, seat: usize, ledger: &mut Ledger, (width, height): (f32, f32), cutout: &mut CutoutShadows, timer: &mut GpuPassTimer) {
        if self.atlases.len() <= seat {
            self.atlases.resize_with(seat + 1, || None);
        }
        let settings = ledger.read::<SysRecordPointShadows>().settings.clamped();
        let camera = ledger.read::<SysRecordCamera>().cameras.clone();
        let view_proj = camera
            .get_uniform(width.max(1.0) as i32, height.max(1.0) as i32)
            .view_proj;
        let frustrum = FrustrumPlanes::from_view_proj(view_proj);

        let mut lights = ledger.read::<SysRecordLights>().all_lights.clone();
        let shadowed = shadowed_point_lights(&mut lights, Some(&frustrum), camera.position, &settings);
        let mut drawn = 0;
        if !shadowed.is_empty() {
            let atlas = &mut self.atlases[seat];
            if atlas
                .as_ref()
                .is_none_or(|atlas| atlas.resolution != settings.resolution || atlas.layers != settings.max_lights)
            {
                *atlas = Some(PointShadowAtlas::new(settings.resolution, settings.max_lights, self.next_generation, &self.face_layout));
                self.next_generation += 1;
            }
            let atlas = atlas.as_mut().unwrap();
            let draw_calls = &ledger.read::<SysRecordRendering>().draw_calls;
            drawn = atlas.draw(encoder, (&self.pipeline, &self.cutout_pipeline), cutout, seat, &mut lights, &shadowed, draw_calls, timer);
        }
        let count = shadowed.len();
        ledger.write::<SysRecordLights>(|x| {
            x.all_lights = lights;
            x.shadowed_lights = count;
            x.shadow_lights_drawn = drawn;
        });
    }

    /// The atlas a seat's lights sample, and its generation (0 for the empty atlas of a seat that never had one).
    pub fn atlas_view(&self, seat: usize) -> (&TextureView, u64) {
        match self.atlases.get(seat).and_then(|atlas| atlas.as_ref()) {
            Some(atlas) => (&atlas.array_view, atlas.generation),
            None => (&self.empty_view, 0),
        }
    }
}
