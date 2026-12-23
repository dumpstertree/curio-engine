use bytemuck::{Pod, Zeroable};
use camera::SysRecordCamera;
use curio_core::{Ledger, PassCounts, Services};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use ext_rendering::{AmbientOcclusionSettings, SysRecordAmbientOcclusion};
use std::borrow::Cow;
use std::sync::Arc;

use crate::PostProcessResources;
use crate::gpu_pass_timer::GpuPassTimer;
use crate::render_feature_post_process::{PostProcessSource, RenderFeaturePostProcess};

const VISIBILITY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct AoUniform {
    radius: f32,
    intensity: f32,
    bias: f32,
    tan_half_fov: f32,
    near: f32,
    far: f32,
    aspect: f32,
    _pad: f32,
    texel: [f32; 2],
    _pad2: [f32; 2],
}

/// Ambient occlusion driven by `SysRecordAmbientOcclusion`, reconstructed from the 3D pass's depth with the first seat's camera.
pub struct RenderFeaturePostProcessAmbientOcclusion {
    ao_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    visibility: wgpu::TextureView,
    ao_group: wgpu::BindGroup,
    // indexed by PostProcessSource: offscreen, view_a, view_b
    composite_groups: [wgpu::BindGroup; 3],
    size: (u32, u32),
    uploaded: Option<AoUniform>,
}

impl RenderFeaturePostProcessAmbientOcclusion {
    pub fn new(device: Arc<wgpu::Device>, format: wgpu::TextureFormat, post_resources: &PostProcessResources, scene_depth_view: &wgpu::TextureView, offscreen_view: &wgpu::TextureView, (width, height): (u32, u32)) -> Box<Self> {
        let visibility = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("ambient occlusion visibility"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: VISIBILITY_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ambient occlusion sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ambient occlusion uniform"),
            contents: bytemuck::bytes_of(&AoUniform::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ambient occlusion shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../postprocess_ambient_occlusion.wgsl"))),
        });

        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let float_texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let ao_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ambient occlusion layout"),
            entries: &[
                entry(2, uniform),
                entry(
                    3,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ambient occlusion composite layout"),
            entries: &[entry(0, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)), entry(1, float_texture), entry(2, uniform), entry(4, float_texture)],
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
        let ao_pipeline = pipeline("ambient occlusion", &ao_layout, "fs_ao", VISIBILITY_FORMAT);
        let composite_pipeline = pipeline("ambient occlusion composite", &composite_layout, "fs_composite", format);

        let ao_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ambient occlusion group"),
            layout: &ao_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(scene_depth_view),
                },
            ],
        });
        let composite_group = |source: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ambient occlusion composite group"),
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
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&visibility),
                    },
                ],
            })
        };
        let composite_groups = [offscreen_view, &post_resources.view_a, &post_resources.view_b].map(composite_group);

        Box::new(Self {
            ao_pipeline,
            composite_pipeline,
            uniform_buffer,
            visibility,
            ao_group,
            composite_groups,
            size: (width, height),
            uploaded: None,
        })
    }

    fn uniform(&self, settings: &AmbientOcclusionSettings, camera: &SysRecordCamera) -> AoUniform {
        let (width, height) = self.size;
        let snapshot = &camera.cameras;
        AoUniform {
            radius: settings.radius.max(0.0001),
            intensity: settings.intensity,
            bias: settings.bias,
            tan_half_fov: (snapshot.fovy.to_radians() * 0.5).tan(),
            near: snapshot.znear,
            far: snapshot.zfar,
            aspect: width as f32 / height as f32,
            _pad: 0.0,
            texel: [1.0 / width as f32, 1.0 / height as f32],
            _pad2: [0.0; 2],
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

impl RenderFeaturePostProcess for RenderFeaturePostProcessAmbientOcclusion {
    fn name(&self) -> &'static str {
        "ambient occlusion"
    }
    fn prepare(&mut self, ledger: Option<&Ledger>) -> bool {
        let Some(ledger) = ledger else {
            return false;
        };
        let record = ledger.read::<SysRecordAmbientOcclusion>();
        if !record.enabled {
            return false;
        }
        // the camera's near, far and fov feed the uniform too, so all of it is compared, not just the settings
        let uniform = self.uniform(&record.settings, &ledger.read::<SysRecordCamera>());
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
        Self::pass(encoder, "ambient occlusion pass", &self.visibility, &self.ao_pipeline, &self.ao_group, first);
        Self::pass(encoder, "ambient occlusion composite pass", output_view, &self.composite_pipeline, &self.composite_groups[index], last);
    }
}
