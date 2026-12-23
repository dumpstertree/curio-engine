use bytemuck::{Pod, Zeroable};
use camera::SysRecordCamera;
use camera::camera_snapshot::CameraSnapshot;
use curio_core::{Ledger, PassCounts, Services};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use ext_rendering::{FogSettings, SysRecordFog};
use std::borrow::Cow;
use std::sync::Arc;

use crate::PostProcessResources;
use crate::render_feature_post_process::{PostProcessSource, RenderFeaturePostProcess};

/// Prepended to the fog and fog scattering shaders: `fog_load_depth`, `fog_linear_depth`, `fog_ramp`.
pub const FOG_COMMON_WGSL: &str = include_str!("../postprocess_fog_common.wgsl");

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct FogUniform {
    color: [f32; 4],
    start: f32,
    end: f32,
    near: f32,
    far: f32,
}

/// Distance fog over the 3D frame (`SysRecordFog`); skipped while it is off.
pub struct RenderFeaturePostProcessFog {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    // indexed by PostProcessSource: offscreen, view_a, view_b
    groups: [wgpu::BindGroup; 3],
    uploaded: Option<FogUniform>,
}

impl RenderFeaturePostProcessFog {
    pub fn new(device: Arc<wgpu::Device>, format: wgpu::TextureFormat, post_resources: &PostProcessResources, depth_view: &wgpu::TextureView, offscreen_view: &wgpu::TextureView) -> Box<Self> {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fog sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fog uniform"),
            contents: bytemuck::bytes_of(&Self::uniform(&FogSettings::default(), &CameraSnapshot::default())),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fog shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{FOG_COMMON_WGSL}\n{}", include_str!("../postprocess_fog.wgsl")))),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fog layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fog pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("fog pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_fullscreen"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_fullscreen"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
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
        });
        let group = |source: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fog group"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(depth_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: uniform_buffer.as_entire_binding(),
                    },
                ],
            })
        };
        let groups = [offscreen_view, &post_resources.view_a, &post_resources.view_b].map(group);

        Box::new(Self { pipeline, uniform_buffer, groups, uploaded: None })
    }

    fn uniform(settings: &FogSettings, camera: &CameraSnapshot) -> FogUniform {
        let c = settings.color;
        FogUniform {
            color: [c.as_r_01(), c.as_g_01(), c.as_b_01(), 1.0],
            start: settings.start,
            end: settings.end,
            near: camera.znear,
            far: camera.zfar,
        }
    }
}

impl RenderFeaturePostProcess for RenderFeaturePostProcessFog {
    fn name(&self) -> &'static str {
        "fog"
    }
    fn prepare(&mut self, ledger: Option<&Ledger>) -> bool {
        let Some(ledger) = ledger else {
            return false;
        };
        let record = ledger.read::<SysRecordFog>();
        if !record.enabled {
            return false;
        }
        let uniform = Self::uniform(&record.settings, &ledger.read::<SysRecordCamera>().cameras);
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
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fog pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: output_view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes,
            occlusion_query_set: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.groups[index], &[]);
        pass.draw(0..3, 0..1);
        PassCounts::count("post", 3, 1);
    }
}
