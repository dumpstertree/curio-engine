use bytemuck::{Pod, Zeroable};
use camera::SysRecordCamera;
use curio_core::{Ledger, PassCounts, Services};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use ext_rendering::{GlobalIlluminationSettings, SysRecordGlobalIllumination};
use std::borrow::Cow;
use std::sync::Arc;

use crate::PostProcessResources;
use crate::gpu_pass_timer::GpuPassTimer;
use crate::render_feature_post_process::{PostProcessSource, RenderFeaturePostProcess};

const GATHER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const MIN_SAMPLES: u32 = 4;
const MAX_SAMPLES: u32 = 32;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct GiUniform {
    strength: f32,
    radius: f32,
    tan_half_fov: f32,
    near: f32,
    far: f32,
    aspect: f32,
    samples: u32,
    _pad: f32,
    texel: [f32; 2],
    _pad2: [f32; 2],
}

/// Screen space global illumination driven by `SysRecordGlobalIllumination`: a half resolution gather of nearby lit colour from the
/// scene and the 3D pass's depth with the first seat's camera, blurred by depth and added over the frame.
pub struct RenderFeaturePostProcessGlobalIllumination {
    gather_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    gathered: wgpu::TextureView,
    // both indexed by PostProcessSource: offscreen, view_a, view_b
    gather_groups: [wgpu::BindGroup; 3],
    composite_groups: [wgpu::BindGroup; 3],
    size: (u32, u32),
    uploaded: Option<GiUniform>,
}

impl RenderFeaturePostProcessGlobalIllumination {
    pub fn new(device: Arc<wgpu::Device>, format: wgpu::TextureFormat, post_resources: &PostProcessResources, scene_depth_view: &wgpu::TextureView, offscreen_view: &wgpu::TextureView, (width, height): (u32, u32)) -> Box<Self> {
        let gathered = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("global illumination gather"),
                size: wgpu::Extent3d {
                    width: width.div_ceil(2).max(1),
                    height: height.div_ceil(2).max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: GATHER_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());

        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("global illumination uniform"),
            contents: bytemuck::bytes_of(&GiUniform::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("global illumination shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../postprocess_global_illumination.wgsl"))),
        });

        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let float_texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let depth_texture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let gather_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("global illumination gather layout"),
            entries: &[entry(1, float_texture), entry(2, uniform), entry(3, depth_texture)],
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("global illumination composite layout"),
            entries: &[entry(1, float_texture), entry(2, uniform), entry(3, depth_texture), entry(4, float_texture)],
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
        let gather_pipeline = pipeline("global illumination gather", &gather_layout, "fs_gather", GATHER_FORMAT);
        let composite_pipeline = pipeline("global illumination composite", &composite_layout, "fs_composite", format);

        fn bind(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource }
        }
        let sources = [offscreen_view, &post_resources.view_a, &post_resources.view_b];
        let gather_groups = sources.map(|source| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("global illumination gather group"),
                layout: &gather_layout,
                entries: &[bind(1, wgpu::BindingResource::TextureView(source)), bind(2, uniform_buffer.as_entire_binding()), bind(3, wgpu::BindingResource::TextureView(scene_depth_view))],
            })
        });
        let composite_groups = sources.map(|source| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("global illumination composite group"),
                layout: &composite_layout,
                entries: &[
                    bind(1, wgpu::BindingResource::TextureView(source)),
                    bind(2, uniform_buffer.as_entire_binding()),
                    bind(3, wgpu::BindingResource::TextureView(scene_depth_view)),
                    bind(4, wgpu::BindingResource::TextureView(&gathered)),
                ],
            })
        });

        Box::new(Self {
            gather_pipeline,
            composite_pipeline,
            uniform_buffer,
            gathered,
            gather_groups,
            composite_groups,
            size: (width, height),
            uploaded: None,
        })
    }

    fn uniform(&self, settings: &GlobalIlluminationSettings, camera: &SysRecordCamera) -> GiUniform {
        let (width, height) = self.size;
        let snapshot = &camera.cameras;
        GiUniform {
            strength: settings.strength,
            radius: settings.radius.max(0.0001),
            tan_half_fov: (snapshot.fovy.to_radians() * 0.5).tan(),
            near: snapshot.znear,
            far: snapshot.zfar,
            aspect: width as f32 / height as f32,
            samples: settings.samples.clamp(MIN_SAMPLES, MAX_SAMPLES),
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

impl RenderFeaturePostProcess for RenderFeaturePostProcessGlobalIllumination {
    fn name(&self) -> &'static str {
        "global illumination"
    }
    fn prepare(&mut self, ledger: Option<&Ledger>) -> bool {
        let Some(ledger) = ledger else {
            return false;
        };
        let record = ledger.read::<SysRecordGlobalIllumination>();
        // no strength adds nothing, so the passes are skipped rather than run for an unchanged frame
        if !record.enabled || record.settings.strength <= 0.0 {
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
        Self::pass(encoder, "global illumination gather pass", &self.gathered, &self.gather_pipeline, &self.gather_groups[index], first);
        Self::pass(encoder, "global illumination composite pass", output_view, &self.composite_pipeline, &self.composite_groups[index], last);
    }
}
