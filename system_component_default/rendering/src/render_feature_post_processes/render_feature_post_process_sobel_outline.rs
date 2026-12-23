use bytemuck::{Pod, Zeroable};
use camera::SysRecordCamera;
use camera::camera_snapshot::CameraSnapshot;
use curio_core::{Ledger, PassCounts, Services};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use ext_rendering::{OutlineSettings, SysRecordOutline};
use std::borrow::Cow;
use std::sync::Arc;

use crate::PostProcessResources;
use crate::render_feature_post_process::{PostProcessSource, RenderFeaturePostProcess};

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct OutlineUniform {
    threshold: f32,
    color_edge_scale: f32,
    depth_edge_scale: f32,
    depth_threshold: f32,
    darkness: f32,
    near: f32,
    far: f32,
    _pad: f32,
}

/// Edge outlines over the 3D frame (`SysRecordOutline`); skipped while it is off.
pub struct RenderFeaturePostProcessOutline {
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    // indexed by PostProcessSource: offscreen, view_a, view_b
    groups: [wgpu::BindGroup; 3],
    uploaded: Option<OutlineUniform>,
}

impl RenderFeaturePostProcessOutline {
    pub fn new(device: Arc<wgpu::Device>, format: wgpu::TextureFormat, post_resources: &PostProcessResources, depth_view: &wgpu::TextureView, offscreen_view: &wgpu::TextureView) -> Box<Self> {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("outline sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("outline uniform"),
            contents: bytemuck::bytes_of(&Self::uniform(&OutlineSettings::default(), &CameraSnapshot::default())),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("outline shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../postprocess_outline.wgsl"))),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("outline layout"),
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
            label: Some("outline pipeline layout"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("outline pipeline"),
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
                label: Some("outline group"),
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

    fn uniform(settings: &OutlineSettings, camera: &CameraSnapshot) -> OutlineUniform {
        OutlineUniform {
            threshold: settings.threshold,
            color_edge_scale: settings.color_edge_scale,
            depth_edge_scale: settings.depth_edge_scale,
            depth_threshold: settings.depth_threshold,
            darkness: settings.darkness.clamp(0.0, 1.0),
            near: camera.znear,
            far: camera.zfar,
            _pad: 0.0,
        }
    }
}

impl RenderFeaturePostProcess for RenderFeaturePostProcessOutline {
    fn name(&self) -> &'static str {
        "outline"
    }
    fn prepare(&mut self, ledger: Option<&Ledger>) -> bool {
        let Some(ledger) = ledger else {
            return false;
        };
        let record = ledger.read::<SysRecordOutline>();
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
            label: Some("outline pass"),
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
