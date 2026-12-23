use bytemuck::{Pod, Zeroable};
use camera::SysRecordCamera;
use cgmath::SquareMatrix;
use curio_core::{PassCounts, Services, Vector2};
use egui_wgpu::wgpu;
use ext_rendering::{SysRecordSunShafts, SysRecordWorldCurvature};
use lighting::SysRecordSun;
use std::borrow::Cow;
use std::sync::Arc;

use crate::PostProcessResources;
use crate::gpu_pass_timer::GpuPassTimer;
use crate::post_process_seats::PostProcessSeats;
use crate::render_feature_3d::Viewport;
use crate::render_feature_post_process::{PostProcessSource, RenderFeaturePostProcess};
use crate::render_feature_post_processes::render_feature_post_process_fog::FOG_COMMON_WGSL;
use crate::shadow_system::DEFAULT_SHADOW_DISTANCE;

const SHAFTS_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const MIN_STEPS: u32 = 4;
const MAX_STEPS: u32 = 64;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SeatUniform {
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    to_sun: [f32; 4],
    color: [f32; 4],
    viewport: [f32; 4],
    params: [f32; 4],
    frame: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CompositeUniform {
    range: [f32; 4],
}

/// Sun shafts (`SysRecordSunShafts`): each seat's air is marched through its sun shadow map at half resolution, blurred by depth and
/// added over the frame, so lit air glows and shadowed air stays dark; skipped unless a seat has a sun shadow map.
pub struct RenderFeaturePostProcessSunShafts {
    device: Arc<wgpu::Device>,
    march_pipeline: wgpu::RenderPipeline,
    blur_x_pipeline: wgpu::RenderPipeline,
    blur_y_pipeline: wgpu::RenderPipeline,
    composite_pipeline: wgpu::RenderPipeline,
    march_layout: wgpu::BindGroupLayout,
    depth_view: wgpu::TextureView,
    // one uniform and bind group per seat, grown as seats appear
    seat_groups: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    // the march writes a, the blur goes a to b and back to a, the composite reads a
    shafts_a: wgpu::TextureView,
    shafts_b: wgpu::TextureView,
    blur_x_group: wgpu::BindGroup,
    blur_y_group: wgpu::BindGroup,
    composite_buffer: wgpu::Buffer,
    // indexed by PostProcessSource: offscreen, view_a, view_b
    composite_groups: [wgpu::BindGroup; 3],
    size: (u32, u32),
    half_size: (u32, u32),
    // this frame's seats to march: seat, its rect in the half resolution target, its shadow map
    draws: Vec<(usize, Viewport, wgpu::BindGroup)>,
}

impl RenderFeaturePostProcessSunShafts {
    pub fn new(device: Arc<wgpu::Device>, format: wgpu::TextureFormat, post_resources: &PostProcessResources, depth_view: &wgpu::TextureView, offscreen_view: &wgpu::TextureView, shadow_layout: &wgpu::BindGroupLayout, size: (u32, u32)) -> Box<Self> {
        let half_size = (size.0.div_ceil(2).max(1), size.1.div_ceil(2).max(1));
        let target = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: half_size.0,
                        height: half_size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: SHAFTS_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let shafts_a = target("sun shafts a");
        let shafts_b = target("sun shafts b");
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sun shafts shader"),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{FOG_COMMON_WGSL}\n{}", include_str!("../postprocess_sun_shafts.wgsl")))),
        });

        let texture_entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let uniform_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let float = wgpu::TextureSampleType::Float { filterable: false };
        let march_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun shafts march layout"),
            entries: &[texture_entry(0, wgpu::TextureSampleType::Depth), uniform_entry(1)],
        });
        let blur_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun shafts blur layout"),
            entries: &[texture_entry(2, float)],
        });
        let composite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sun shafts composite layout"),
            entries: &[texture_entry(2, float), texture_entry(3, float), uniform_entry(4), texture_entry(5, wgpu::TextureSampleType::Depth)],
        });

        let pipeline = |label, layouts: &[&wgpu::BindGroupLayout], entry_point, target| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: layouts,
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
        let march_pipeline = pipeline("sun shafts march", &[&march_layout, shadow_layout], "fs_march", SHAFTS_FORMAT);
        let blur_x_pipeline = pipeline("sun shafts blur x", &[&blur_layout], "fs_blur_x", SHAFTS_FORMAT);
        let blur_y_pipeline = pipeline("sun shafts blur y", &[&blur_layout], "fs_blur_y", SHAFTS_FORMAT);
        let composite_pipeline = pipeline("sun shafts composite", &[&composite_layout], "fs_composite", format);

        fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource }
        }
        let blur_group = |source: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sun shafts blur group"),
                layout: &blur_layout,
                entries: &[entry(2, wgpu::BindingResource::TextureView(source))],
            })
        };
        let blur_x_group = blur_group(&shafts_a);
        let blur_y_group = blur_group(&shafts_b);
        let composite_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sun shafts composite uniform"),
            size: std::mem::size_of::<CompositeUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let composite_group = |source: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sun shafts composite group"),
                layout: &composite_layout,
                entries: &[
                    entry(2, wgpu::BindingResource::TextureView(&shafts_a)),
                    entry(3, wgpu::BindingResource::TextureView(source)),
                    entry(4, composite_buffer.as_entire_binding()),
                    entry(5, wgpu::BindingResource::TextureView(depth_view)),
                ],
            })
        };
        let composite_groups = [offscreen_view, &post_resources.view_a, &post_resources.view_b].map(composite_group);

        Box::new(Self {
            device,
            march_pipeline,
            blur_x_pipeline,
            blur_y_pipeline,
            composite_pipeline,
            march_layout,
            depth_view: depth_view.clone(),
            seat_groups: Vec::new(),
            shafts_a,
            shafts_b,
            blur_x_group,
            blur_y_group,
            composite_buffer,
            composite_groups,
            size,
            half_size,
            draws: Vec::new(),
        })
    }

    fn seat_group(&mut self, seat: usize) -> &(wgpu::Buffer, wgpu::BindGroup) {
        while self.seat_groups.len() <= seat {
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sun shafts seat uniform"),
                size: std::mem::size_of::<SeatUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sun shafts seat group"),
                layout: &self.march_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&self.depth_view),
                    },
                    wgpu::BindGroupEntry { binding: 1, resource: buffer.as_entire_binding() },
                ],
            });
            self.seat_groups.push((buffer, group));
        }
        &self.seat_groups[seat]
    }

    fn pass<'a>(encoder: &'a mut wgpu::CommandEncoder, label: &str, target: &wgpu::TextureView, clear: bool, timestamp_writes: Option<wgpu::RenderPassTimestampWrites>) -> wgpu::RenderPass<'a> {
        let load = if clear { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes,
            occlusion_query_set: None,
        })
    }
}

impl RenderFeaturePostProcess for RenderFeaturePostProcessSunShafts {
    fn name(&self) -> &'static str {
        "sun shafts"
    }
    fn prepare_seats(&mut self, seats: &PostProcessSeats) {
        self.draws.clear();
        let Some(first) = seats.ledgers.first() else {
            return;
        };
        let record = first.read::<SysRecordSunShafts>();
        if !record.enabled || seats.size != self.size {
            return;
        }
        let settings = record.settings;
        let first_camera = &first.read::<SysRecordCamera>().cameras;
        let frame = [first_camera.znear, first_camera.zfar, self.size.0 as f32, self.size.1 as f32];
        let queue = Services::get().gpu.queue();
        queue.write_buffer(&self.composite_buffer, 0, bytemuck::bytes_of(&CompositeUniform { range: frame }));

        let full = Vector2::new(self.size.0 as f32, self.size.1 as f32);
        let half = Vector2::new(self.half_size.0 as f32, self.half_size.1 as f32);
        for (seat, (ledger, mapping)) in seats.ledgers.iter().zip(seats.mappings).enumerate() {
            // a seat without a shadow map has nothing to cast shafts, so its air stays unlit
            if !seats.shadows.has_map(seat) {
                continue;
            }
            let Some(shadow_group) = seats.shadows.sampling_bind_group_for(seat) else {
                continue;
            };
            let viewport = Viewport::new(full, mapping.viewport_min, mapping.viewport_max);
            let camera = &ledger.read::<SysRecordCamera>().cameras;
            let view_proj: cgmath::Matrix4<f32> = camera
                .get_uniform(viewport.width as i32, viewport.height as i32)
                .view_proj
                .into();
            let Some(inverse) = view_proj
                .cast::<f64>()
                .and_then(|m| m.invert())
                .and_then(|m| m.cast::<f32>())
            else {
                continue;
            };
            let sun = ledger.read::<SysRecordSun>();
            let to_sun = sun.direction * (-1.0 / sun.direction.magnitude());
            let reach = match (settings.max_distance > 0.0, sun.shadow_distance > 0.0) {
                (true, _) => settings.max_distance,
                (false, true) => sun.shadow_distance,
                (false, false) => DEFAULT_SHADOW_DISTANCE,
            };
            let (bend_x, bend_z) = ledger.read::<SysRecordWorldCurvature>().strengths();
            let (sun_color, tint, intensity) = (sun.color, settings.tint, settings.intensity.max(0.0));
            let uniform = SeatUniform {
                inv_view_proj: inverse.into(),
                eye: [camera.position.x, camera.position.y, camera.position.z, reach.min(camera.zfar)],
                to_sun: [to_sun.x, to_sun.y, to_sun.z, settings.anisotropy],
                color: [sun_color.as_r_01() * tint.as_r_01() * intensity, sun_color.as_g_01() * tint.as_g_01() * intensity, sun_color.as_b_01() * tint.as_b_01() * intensity, settings.density.max(0.0)],
                viewport: [viewport.x, viewport.y, viewport.width, viewport.height],
                params: [bend_x, bend_z, settings.steps.clamp(MIN_STEPS, MAX_STEPS) as f32, 0.0],
                frame,
            };
            queue.write_buffer(&self.seat_group(seat).0, 0, bytemuck::bytes_of(&uniform));
            self.draws
                .push((seat, Viewport::new(half, mapping.viewport_min, mapping.viewport_max), shadow_group.clone()));
        }
    }
    fn prepare(&mut self, _ledger: Option<&curio_core::Ledger>) -> bool {
        !self.draws.is_empty()
    }

    fn render(&mut self, encoder: &mut wgpu::CommandEncoder, _input_view: &wgpu::TextureView, output_view: &wgpu::TextureView, source: PostProcessSource, timestamp_writes: Option<wgpu::RenderPassTimestampWrites>) {
        let index = match source {
            PostProcessSource::Offscreen => 0,
            PostProcessSource::ViewA => 1,
            PostProcessSource::ViewB => 2,
        };
        // the feature is timed as a whole, from its first pass to its last
        let (first, last) = GpuPassTimer::split(timestamp_writes);
        {
            // cleared first, so seats without shafts add nothing
            let mut pass = Self::pass(encoder, "sun shafts march pass", &self.shafts_a, true, first);
            pass.set_pipeline(&self.march_pipeline);
            for (seat, viewport, shadow_group) in &self.draws {
                pass.set_viewport(viewport.x, viewport.y, viewport.width, viewport.height, 0.0, 1.0);
                pass.set_bind_group(0, &self.seat_groups[*seat].1, &[]);
                pass.set_bind_group(1, shadow_group, &[]);
                pass.draw(0..3, 0..1);
                PassCounts::count("post", 3, 1);
            }
        }
        for (label, target, pipeline, group) in [("sun shafts blur x pass", &self.shafts_b, &self.blur_x_pipeline, &self.blur_x_group), ("sun shafts blur y pass", &self.shafts_a, &self.blur_y_pipeline, &self.blur_y_group)] {
            let mut pass = Self::pass(encoder, label, target, false, None);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
            PassCounts::count("post", 3, 1);
        }
        let mut pass = Self::pass(encoder, "sun shafts composite pass", output_view, false, last);
        pass.set_pipeline(&self.composite_pipeline);
        pass.set_bind_group(0, &self.composite_groups[index], &[]);
        pass.draw(0..3, 0..1);
        PassCounts::count("post", 3, 1);
    }
}
