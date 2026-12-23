use bytemuck::{Pod, Zeroable};
use curio_core::{Ledger, PassCounts, Services};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use ext_rendering::{BloomSettings, SysRecordBloom};
use std::borrow::Cow;
use std::sync::Arc;

use crate::PostProcessResources;
use crate::gpu_pass_timer::GpuPassTimer;
use crate::render_feature_post_process::{PostProcessSource, RenderFeaturePostProcess};
use crate::render_feature_post_processes::blur_pyramid::{BlurPyramid, PYRAMID_COMMON_WGSL, PYRAMID_FORMAT};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BloomUniform {
    threshold: f32,
    knee: f32,
    intensity: f32,
    scale: f32,
}

/// Bloom driven by `SysRecordBloom`: skipped while disabled, its settings uploaded whenever they change.
pub struct RenderFeaturePostProcessBloom {
    prefilter_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    pyramid: BlurPyramid,
    // indexed by PostProcessSource: offscreen, view_a, view_b
    prefilter_groups: [wgpu::BindGroup; 3],
    composite_groups: [wgpu::BindGroup; 3],
    uploaded: Option<BloomSettings>,
}

impl RenderFeaturePostProcessBloom {
    pub fn new(device: Arc<wgpu::Device>, format: wgpu::TextureFormat, post_resources: &PostProcessResources, offscreen_view: &wgpu::TextureView, size: (u32, u32)) -> Box<Self> {
        let pyramid = BlurPyramid::new(&device, "bloom pyramid", size);

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bloom sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bloom uniform"),
            contents: bytemuck::bytes_of(&Self::uniform(&BloomSettings::default(), 1.0, 1)),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{PYRAMID_COMMON_WGSL}\n{}", include_str!("../postprocess_bloom.wgsl")))),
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
        // the composite reads the glow beside the frame; a single-texture pass must not bind a texture it renders into
        let single_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom single layout"),
            entries: &[sampler_entry, texture_entry(1), uniform_entry],
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom composite layout"),
            entries: &[sampler_entry, texture_entry(1), uniform_entry, texture_entry(3)],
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
        let prefilter_pipeline = pipeline("bloom prefilter", &single_layout, "fs_prefilter", PYRAMID_FORMAT);
        let composite_pipeline = pipeline("bloom composite", &composite_layout, "fs_composite", format);

        let single_group = |label, source: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &single_layout,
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
                        resource: uniform_buffer.as_entire_binding(),
                    },
                ],
            })
        };
        let composite_group = |label, source: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &composite_layout,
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
                        resource: uniform_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(pyramid.first_level()),
                    },
                ],
            })
        };
        let sources = [offscreen_view, &post_resources.view_a, &post_resources.view_b];
        let prefilter_groups = sources.map(|source| single_group("bloom prefilter group", source));
        let composite_groups = sources.map(|source| composite_group("bloom composite group", source));

        Box::new(Self {
            prefilter_pipeline,
            composite_pipeline,
            uniform_buffer,
            pyramid,
            prefilter_groups,
            composite_groups,
            uploaded: None,
        })
    }

    // the pyramid sums its levels, so the glow is divided by their count to keep its brightness at any resolution
    fn uniform(settings: &BloomSettings, scale: f32, level_count: usize) -> BloomUniform {
        BloomUniform {
            threshold: settings.threshold,
            knee: settings.knee,
            intensity: settings.intensity / level_count as f32,
            scale,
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

impl RenderFeaturePostProcess for RenderFeaturePostProcessBloom {
    fn name(&self) -> &'static str {
        "bloom"
    }
    fn prepare(&mut self, ledger: Option<&Ledger>) -> bool {
        let Some(record) = ledger.map(|l| l.read::<SysRecordBloom>()) else {
            return false;
        };
        if !record.enabled {
            return false;
        }
        if self.uploaded != Some(record.settings) {
            let scale = self.pyramid.set_radius(record.settings.radius);
            Services::get()
                .gpu
                .queue()
                .write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&Self::uniform(&record.settings, scale, self.pyramid.level_count())));
            self.uploaded = Some(record.settings);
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
        Self::pass(encoder, "bloom prefilter pass", self.pyramid.first_level(), &self.prefilter_pipeline, &self.prefilter_groups[index], first);
        self.pyramid.blur(encoder);
        Self::pass(encoder, "bloom composite pass", output_view, &self.composite_pipeline, &self.composite_groups[index], last);
    }
}
