use crate::{camera_rendering_components::CameraRenderingComponents, render_feature_3d::RenderFeature3D, render_feature_3ds::particle_gpu_instance::ParticleGpuInstance};
use camera::SysRecordCamera;
use curio_core::{Assets, Ledger, PassCounts, Services, TextureAsset};
use egui_wgpu::wgpu::{self, BindGroup, BindGroupLayout, BlendComponent, BlendFactor, BlendOperation, BlendState, Buffer, BufferDescriptor, BufferUsages, ColorTargetState, CompareFunction, DepthStencilState, Device, FragmentState, RenderPass, RenderPipeline};
use ext_particles::{ParticleBlend, SysRecordParticleDraws};
use std::{borrow::Cow, collections::HashMap};

/// Draws `SysRecordParticleDraws` after the opaque meshes: depth tested but not written, alpha (sorted far to near) then additive.
pub struct RenderFeatureDrawParticles {
    gpu: Option<ParticleGpu>,
    textures: HashMap<Option<i16>, BindGroup>,
    // one buffer per camera, since every camera's writes land before the pass is submitted
    buffers: Vec<Option<(Buffer, usize)>>,
}
struct ParticleGpu {
    texture_layout: BindGroupLayout,
    alpha: RenderPipeline,
    additive: RenderPipeline,
    white: TextureAsset,
}
impl RenderFeatureDrawParticles {
    pub fn new() -> Box<RenderFeatureDrawParticles> {
        Box::new(RenderFeatureDrawParticles {
            gpu: None,
            textures: HashMap::new(),
            buffers: Vec::new(),
        })
    }
    fn ensure_gpu(&mut self, device: &Device, camera: &CameraRenderingComponents) {
        if self.gpu.is_some() {
            return;
        }
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particle shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(include_str!("../particles.wgsl"))),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particle pipeline layout"),
            bind_group_layouts: &[&texture_layout, &camera.camera_bind_group_layout],
            push_constant_ranges: &[],
        });
        let additive_blend = BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::SrcAlpha,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        };
        let pipeline = |blend: BlendState, label: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[ParticleGpuInstance::desc()],
                    compilation_options: Default::default(),
                },
                fragment: Some(FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(ColorTargetState {
                        format: curio_core::Gpu::SCENE_COLOR_FORMAT,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(DepthStencilState {
                    format: TextureAsset::DEPTH_FORMAT,
                    depth_write_enabled: false,
                    depth_compare: CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState { count: 1, mask: !0, alpha_to_coverage_enabled: false },
                multiview: None,
                cache: None,
            })
        };
        let alpha = pipeline(BlendState::ALPHA_BLENDING, "particle pipeline (alpha)");
        let additive = pipeline(additive_blend, "particle pipeline (additive)");
        let white = TextureAsset::new_from_buffer(Some("particle white"), 1, 1, &[255, 255, 255, 255]);
        self.gpu = Some(ParticleGpu { texture_layout, alpha, additive, white });
    }
    fn texture_bind_group(&mut self, device: &Device, texture: Option<i16>) -> &BindGroup {
        let gpu = self.gpu.as_ref().unwrap();
        self.textures.entry(texture).or_insert_with(|| {
            let loaded = texture.and_then(|uid| Assets::try_load_asset::<TextureAsset>(&uid));
            let asset = loaded.as_deref().unwrap_or(&gpu.white);
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("particle texture"),
                layout: &gpu.texture_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&asset.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&asset.sampler),
                    },
                ],
            })
        })
    }
    fn ensure_buffer(&mut self, device: &Device, camera_index: usize, count: usize) {
        if self.buffers.len() <= camera_index {
            self.buffers.resize_with(camera_index + 1, || None);
        }
        if self.buffers[camera_index]
            .as_ref()
            .is_some_and(|(_, capacity)| *capacity >= count)
        {
            return;
        }
        let capacity = count.next_power_of_two().max(256);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("particle instances"),
            size: (capacity * std::mem::size_of::<ParticleGpuInstance>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.buffers[camera_index] = Some((buffer, capacity));
    }
}
impl RenderFeature3D for RenderFeatureDrawParticles {
    fn render(&mut self, ledger: &mut Ledger, render_pass: &mut RenderPass, camera: &CameraRenderingComponents, camera_index: usize, _: &BindGroupLayout, _: &BindGroup) {
        let draws = ledger.read::<SysRecordParticleDraws>();
        if draws.draw_calls.iter().all(|c| c.is_empty()) {
            return;
        }
        let view = ledger.read::<SysRecordCamera>().cameras.clone();

        // alpha effects far to near, then additive ones, which need no order
        let mut calls: Vec<_> = draws.draw_calls.iter().filter(|c| !c.is_empty()).collect();
        let farthest = |c: &&ext_particles::ParticleDrawCall| {
            c.positions
                .iter()
                .map(|p| (*p - view.position).magnitude())
                .fold(0.0f32, f32::max)
        };
        calls.sort_by(|a, b| {
            (a.blend == ParticleBlend::Additive)
                .cmp(&(b.blend == ParticleBlend::Additive))
                .then(farthest(b).total_cmp(&farthest(a)))
        });

        let mut instances: Vec<ParticleGpuInstance> = Vec::new();
        let mut ranges = Vec::with_capacity(calls.len());
        for call in &calls {
            let start = instances.len();
            let round = call.texture.is_none();
            instances.extend(
                call.quads(view.position, view.rotation)
                    .iter()
                    .map(|q| ParticleGpuInstance::new(q, round)),
            );
            ranges.push((call.texture, call.blend, start as u32, instances.len() as u32));
        }

        let s = Services::get();
        let device = s.gpu.device();
        self.ensure_gpu(device, camera);
        self.ensure_buffer(device, camera_index, instances.len());
        for (texture, _, _, _) in &ranges {
            self.texture_bind_group(device, *texture);
        }
        let (buffer, _) = self.buffers[camera_index].as_ref().unwrap();
        s.gpu
            .queue()
            .write_buffer(buffer, 0, bytemuck::cast_slice(&instances));

        let gpu = self.gpu.as_ref().unwrap();
        render_pass.set_vertex_buffer(0, buffer.slice(..));
        render_pass.set_bind_group(1, &camera.camera_bind_group, &[(256 * camera_index) as u32]);
        let mut current: Option<ParticleBlend> = None;
        for (texture, blend, start, end) in ranges {
            if current != Some(blend) {
                render_pass.set_pipeline(if blend == ParticleBlend::Additive { &gpu.additive } else { &gpu.alpha });
                current = Some(blend);
            }
            render_pass.set_bind_group(0, &self.textures[&texture], &[]);
            render_pass.draw(0..6, start..end);
            PassCounts::count("particles", 6, end - start);
        }
    }
    // SysRecordParticleDraws is replaced every particle tick, so a frame drawn twice still has its particles
    fn clear(&mut self, _: &mut Ledger) {}
}
