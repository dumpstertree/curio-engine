use bytemuck::{Pod, Zeroable};
use curio_core::PassCounts;
use curio_core::Services;
use egui_wgpu::wgpu::{self, util::DeviceExt};
use std::borrow::Cow;

pub const PYRAMID_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Prepended to the shader of a pass that feeds the pyramid: `vs_fullscreen`, `pyramid_downsample`, `pyramid_upsample`.
pub const PYRAMID_COMMON_WGSL: &str = include_str!("../postprocess_blur_pyramid_common.wgsl");
// levels below the first, at most
const MAX_LEVELS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PyramidUniform {
    scale: f32,
    weight: f32,
    _pad: [f32; 2],
}

/// A wide, soft blur: the caller renders its input into `first_level` (half the frame), `blur` halves it down a chain of levels and adds them back up into it.
pub struct BlurPyramid {
    down_pipeline: wgpu::RenderPipeline,
    up_pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    // level 0 is half the frame, each next one half the last
    levels: Vec<wgpu::TextureView>,
    // groups[k] samples levels[k]
    groups: Vec<wgpu::BindGroup>,
    frame_height: u32,
    // the level the caller renders into and reads back from (0 unless set_first moved it)
    first: usize,
    // the smallest level used this frame, and the upsample step
    depth: usize,
    scale: f32,
    weight: f32,
}

impl BlurPyramid {
    pub fn new(device: &wgpu::Device, label: &str, (width, height): (u32, u32)) -> Self {
        let mut size = ((width / 2).max(1), (height / 2).max(1));
        let mut levels = Vec::new();
        loop {
            let view = device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: PYRAMID_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default());
            levels.push(view);
            if levels.len() > MAX_LEVELS || size.0 < 2 || size.1 < 2 {
                break;
            }
            size = (size.0 / 2, size.1 / 2);
        }

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some(label),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents: bytemuck::bytes_of(&PyramidUniform { scale: 1.0, weight: 1.0, _pad: [0.0; 2] }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{PYRAMID_COMMON_WGSL}\n{}", include_str!("../postprocess_blur_pyramid.wgsl")))),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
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
            label: Some(label),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = |entry_point, blend| {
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
                        format: PYRAMID_FORMAT,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::COLOR,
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
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let down_pipeline = pipeline("fs_down", wgpu::BlendState::REPLACE);
        let up_pipeline = pipeline("fs_up", wgpu::BlendState { color: add, alpha: add });

        let groups = levels
            .iter()
            .map(|view| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: uniform_buffer.as_entire_binding(),
                        },
                    ],
                })
            })
            .collect();

        BlurPyramid {
            down_pipeline,
            up_pipeline,
            uniform_buffer,
            levels,
            groups,
            frame_height: height,
            first: 0,
            depth: 0,
            scale: 0.0,
            weight: 1.0,
        }
    }

    /// Levels below the first and the upsample step for a spread of `radius`: the smallest level is the same share of the frame height at any resolution (KinoBloom's rule).
    pub fn depth_for(frame_height: u32, radius: f32) -> (usize, f32) {
        let log = (frame_height.max(1) as f32).log2() + radius - 8.0;
        let whole = log.floor();
        ((whole.clamp(1.0, MAX_LEVELS as f32)) as usize, (0.5 + log - whole).clamp(0.5, 1.5))
    }

    /// Sets the spread for the next `blur`; returns the upsample step, for a caller that upsamples `first_level` onto the frame.
    pub fn set_radius(&mut self, radius: f32) -> f32 {
        let (depth, scale) = Self::depth_for(self.frame_height, radius);
        self.depth = depth.min(self.levels.len() - 1).max(self.first);
        if scale != self.scale {
            self.scale = scale;
            self.upload();
        }
        scale
    }

    /// Sets how much each coarser level counts against the finer one it is added to on the way up (1 by default: all levels alike).
    pub fn set_weight(&mut self, weight: f32) {
        let weight = weight.max(0.0);
        if weight != self.weight {
            self.weight = weight;
            self.upload();
        }
    }

    fn upload(&self) {
        let uniform = PyramidUniform { scale: self.scale, weight: self.weight, _pad: [0.0; 2] };
        Services::get()
            .gpu
            .queue()
            .write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniform));
    }

    /// Starts the blur `first` levels below half the frame (1 is a quarter), for a cheaper, coarser blur; call before `set_radius`.
    /// The smallest level stays where the radius puts it, so the spread does not change. Returns the level used, lower on a tiny frame.
    pub fn set_first(&mut self, first: usize) -> usize {
        self.first = first.min(self.levels.len() - 1);
        self.first
    }

    /// Levels the last `blur` summed into `first_level`, itself included: divide by it to keep the input's brightness.
    pub fn level_count(&self) -> usize {
        self.depth - self.first + 1
    }

    /// What the last `blur` summed into `first_level` with its weight, the k-th level counting weight^k: divide by it to keep the input's brightness.
    pub fn weight_sum(&self) -> f32 {
        (0..=self.depth - self.first)
            .map(|k| self.weight.powi(k as i32))
            .sum()
    }

    /// Half the frame, or smaller after `set_first`: render the input here before `blur`, and read the result from it after.
    pub fn first_level(&self) -> &wgpu::TextureView {
        &self.levels[self.first]
    }

    /// Level k: half the frame halved k times; for a caller that binds whichever level `set_first` picks.
    pub fn level(&self, k: usize) -> &wgpu::TextureView {
        &self.levels[k.min(self.levels.len() - 1)]
    }

    pub fn blur(&self, encoder: &mut wgpu::CommandEncoder) {
        for k in self.first + 1..=self.depth {
            Self::pass(encoder, "blur pyramid down", &self.levels[k], &self.down_pipeline, &self.groups[k - 1]);
        }
        for k in (self.first..self.depth).rev() {
            Self::pass(encoder, "blur pyramid up", &self.levels[k], &self.up_pipeline, &self.groups[k + 1]);
        }
    }

    fn pass(encoder: &mut wgpu::CommandEncoder, label: &str, target: &wgpu::TextureView, pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
        PassCounts::count("post", 3, 1);
    }
}
