use bytemuck::{Pod, Zeroable};
use camera::SysRecordCamera;
use camera::camera_snapshot::CameraSnapshot;
use curio_core::{Ledger, PassCounts, Services};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use ext_rendering::{FogScatteringResolution, FogScatteringSettings, FogSettings, SysRecordFog, SysRecordFogScattering};
use std::borrow::Cow;
use std::sync::Arc;

use crate::PostProcessResources;
use crate::gpu_pass_timer::GpuPassTimer;
use crate::render_feature_post_process::{PostProcessSource, RenderFeaturePostProcess};
use crate::render_feature_post_processes::blur_pyramid::{BlurPyramid, PYRAMID_COMMON_WGSL, PYRAMID_FORMAT};
use crate::render_feature_post_processes::render_feature_post_process_fog::FOG_COMMON_WGSL;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct ScatterUniform {
    tint: [f32; 4],
    fog_start: f32,
    fog_end: f32,
    near: f32,
    far: f32,
    fade_start: f32,
    fade_end: f32,
    intensity: f32,
    scale: f32,
    norm: f32,
    prefilter_step: f32,
    fast_upsample: u32,
    _pad: f32,
}

/// Fog that scatters light (`SysRecordFogScattering`, SSMS style): fogged pixels blend toward a wide blur of the frame, so the distance softens and lights halo; skipped unless fog is on too.
pub struct RenderFeaturePostProcessFogScattering {
    prefilter_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    pyramid: BlurPyramid,
    // indexed by PostProcessSource: offscreen, view_a, view_b
    prefilter_groups: [wgpu::BindGroup; 3],
    // [first pyramid level][source]: the composite reads the level the blur started at
    composite_groups: [[wgpu::BindGroup; 3]; 2],
    first: usize,
    uploaded: Option<ScatterUniform>,
}

impl RenderFeaturePostProcessFogScattering {
    pub fn new(device: Arc<wgpu::Device>, format: wgpu::TextureFormat, post_resources: &PostProcessResources, depth_view: &wgpu::TextureView, offscreen_view: &wgpu::TextureView, size: (u32, u32)) -> Box<Self> {
        let pyramid = BlurPyramid::new(&device, "fog scattering pyramid", size);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fog scattering sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fog scattering uniform"),
            contents: bytemuck::bytes_of(&Self::uniform(&FogScatteringSettings::default(), &FogSettings::default(), &CameraSnapshot::default(), 1.0, 1.0)),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fog scattering shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{PYRAMID_COMMON_WGSL}\n{FOG_COMMON_WGSL}\n{}", include_str!("../postprocess_fog_scattering.wgsl")))),
        });

        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let uniform_entry = wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let depth_entry = wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        // the prefilter renders into the pyramid, so it must not bind the pyramid's level as the composite does
        let prefilter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fog scattering prefilter layout"),
            entries: &[sampler_entry, texture_entry(1), uniform_entry],
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fog scattering composite layout"),
            entries: &[sampler_entry, texture_entry(1), uniform_entry, texture_entry(3), depth_entry],
        });

        let pipeline = |label, layout: &wgpu::BindGroupLayout, entry_point, target| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[layout],
                push_constant_ranges: &[],
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_fullscreen"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry_point),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            })
        };
        let prefilter_pipeline = pipeline("fog scattering prefilter", &prefilter_layout, "fs_prefilter", PYRAMID_FORMAT);
        let composite_pipeline = pipeline("fog scattering composite", &composite_layout, "fs_composite", format);

        fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource }
        }
        let prefilter_group = |source: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fog scattering prefilter group"),
                layout: &prefilter_layout,
                entries: &[entry(0, wgpu::BindingResource::Sampler(&sampler)), entry(1, wgpu::BindingResource::TextureView(source)), entry(2, uniform_buffer.as_entire_binding())],
            })
        };
        let composite_group = |level: usize, source: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fog scattering composite group"),
                layout: &composite_layout,
                entries: &[
                    entry(0, wgpu::BindingResource::Sampler(&sampler)),
                    entry(1, wgpu::BindingResource::TextureView(source)),
                    entry(2, uniform_buffer.as_entire_binding()),
                    entry(3, wgpu::BindingResource::TextureView(pyramid.level(level))),
                    entry(4, wgpu::BindingResource::TextureView(depth_view)),
                ],
            })
        };
        let sources = [offscreen_view, &post_resources.view_a, &post_resources.view_b];
        let prefilter_groups = sources.map(prefilter_group);
        let composite_groups = [0, 1].map(|level| sources.map(|source| composite_group(level, source)));

        Box::new(Self {
            prefilter_pipeline,
            composite_pipeline,
            uniform_buffer,
            pyramid,
            prefilter_groups,
            composite_groups,
            first: 0,
            uploaded: None,
        })
    }

    fn uniform(settings: &FogScatteringSettings, fog: &FogSettings, camera: &CameraSnapshot, scale: f32, weight_sum: f32) -> ScatterUniform {
        let t = settings.tint;
        ScatterUniform {
            tint: [t.as_r_01(), t.as_g_01(), t.as_b_01(), 1.0],
            fog_start: fog.start,
            fog_end: fog.end,
            near: camera.znear,
            far: camera.zfar,
            fade_start: settings.start,
            fade_end: settings.end,
            intensity: settings.intensity.max(0.0),
            scale,
            norm: 1.0 / weight_sum.max(0.0001),
            prefilter_step: 1.0,
            fast_upsample: settings.fast_upsample as u32,
            _pad: 0.0,
        }
    }

    fn pass(encoder: &mut wgpu::CommandEncoder, label: &str, target: &wgpu::TextureView, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup, timestamp_writes: Option<wgpu::RenderPassTimestampWrites>) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes,
            occlusion_query_set: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
        PassCounts::count("post", 3, 1);
    }
}

impl RenderFeaturePostProcess for RenderFeaturePostProcessFogScattering {
    fn name(&self) -> &'static str {
        "fog scattering"
    }
    fn prepare(&mut self, ledger: Option<&Ledger>) -> bool {
        let Some(ledger) = ledger else {
            return false;
        };
        let record = ledger.read::<SysRecordFogScattering>();
        let fog = ledger.read::<SysRecordFog>();
        // light scatters only in fog: without it there is nothing to blur toward
        if !record.enabled || !fog.enabled {
            return false;
        }
        self.first = self.pyramid.set_first(match record.settings.resolution {
            FogScatteringResolution::Half => 0,
            FogScatteringResolution::Quarter => 1,
        });
        let scale = self.pyramid.set_radius(record.settings.radius);
        self.pyramid.set_weight(record.settings.blur_weight);
        let mut uniform = Self::uniform(&record.settings, &fog.settings, &ledger.read::<SysRecordCamera>().cameras, scale, self.pyramid.weight_sum());
        uniform.prefilter_step = (1 << self.first) as f32;
        if self.uploaded != Some(uniform) {
            Services::get()
                .gpu
                .queue()
                .write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniform));
            self.uploaded = Some(uniform);
        }
        true
    }

    fn render(&mut self, encoder: &mut wgpu::CommandEncoder, _input_view: &wgpu::TextureView, output_view: &wgpu::TextureView, source: PostProcessSource, timestamp_writes: Option<wgpu::RenderPassTimestampWrites>) {
        let index = match source {
            PostProcessSource::Offscreen => 0,
            PostProcessSource::ViewA => 1,
            PostProcessSource::ViewB => 2,
        };
        // the feature is timed as a whole, from its first pass to its last
        let (first, last) = GpuPassTimer::split(timestamp_writes);
        Self::pass(encoder, "fog scattering prefilter pass", self.pyramid.first_level(), &self.prefilter_pipeline, &self.prefilter_groups[index], first);
        self.pyramid.blur(encoder);
        Self::pass(encoder, "fog scattering composite pass", output_view, &self.composite_pipeline, &self.composite_groups[self.first][index], last);
    }
}
