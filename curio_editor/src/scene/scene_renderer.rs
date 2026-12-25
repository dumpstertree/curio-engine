use crate::scene::{DrawnScene, VegetationRenderer};
use curio_editor_api::{GpuTexture, MeshData};
use egui::{Color32, TextureId};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use egui_wgpu::RenderState;
use glam::Mat4;
use std::collections::HashMap;
use std::sync::Arc;

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SAMPLES: u32 = 4;
const MAX_SIDE: u32 = 4096;
// in frames: long enough for a looping clip to come round without uploading its meshes again
const KEPT_FOR: u64 = 300;

// one lamp over the shoulder, white
const LIGHT: ([f32; 3], [f32; 3]) = ([0.39, 0.78, 0.49], [1.0, 1.0, 1.0]);

/// A mesh on the GPU, kept together with the data its key is the address of.
type Uploaded = (Arc<MeshData>, wgpu::Buffer, wgpu::Buffer, u64);

/// Draws a `DrawnScene` into a texture egui can show, on the device egui itself draws with.
pub struct SceneRenderer {
    gpu: RenderState,
    pipeline: wgpu::RenderPipeline,
    // the same with backs, for vegetation shown in plain colours
    both_sides: wgpu::RenderPipeline,
    vegetation: VegetationRenderer,
    camera: wgpu::Buffer,
    camera_group: wgpu::BindGroup,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white: wgpu::BindGroup,
    white_view: wgpu::TextureView,
    meshes: HashMap<*const MeshData, Uploaded>,
    textures: HashMap<*const (), (GpuTexture, wgpu::BindGroup, u64)>,
    frame: u64,
    target: Option<(u32, u32, [wgpu::TextureView; 3], TextureId)>,
    // the way to the light and its colour
    light: ([f32; 3], [f32; 3]),
    // shows the frame without smoothing, for a low resolution one scaled up
    nearest: bool,
    // as `ViewOptions::wind`
    wind: [[f32; 4]; 2],
}

impl SceneRenderer {
    pub fn new(gpu: RenderState) -> SceneRenderer {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("scene.wgsl"));
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene camera"),
            entries: &[entry(
                0,
                wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene texture"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(1, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[&camera_layout, &texture_layout],
            push_constant_ranges: &[],
        });
        let pipeline = |cull_mode| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("scene"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[
                        wgpu::VertexBufferLayout {
                            array_stride: 32,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
                        },
                        wgpu::VertexBufferLayout {
                            array_stride: 96,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4],
                        },
                    ],
                },
                // the engine culls backs too, so a model that is inside out shows here as it does in the game
                primitive: wgpu::PrimitiveState { cull_mode, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR.into())],
                }),
                multiview: None,
                cache: None,
            })
        };
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene camera"),
            size: 96,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene camera"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() }],
        });
        // as `TextureAsset` samples in the game
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let white = device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("scene white"),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: COLOR,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            Default::default(),
            &[255; 4],
        );
        let white_view = white.create_view(&Default::default());
        let white = bind_texture(device, &texture_layout, &sampler, &white_view);
        SceneRenderer {
            pipeline: pipeline(Some(wgpu::Face::Back)),
            both_sides: pipeline(None),
            vegetation: VegetationRenderer::new(device, COLOR, DEPTH, SAMPLES),
            camera,
            camera_group,
            texture_layout,
            sampler,
            white,
            white_view,
            meshes: HashMap::new(),
            textures: HashMap::new(),
            frame: 0,
            light: LIGHT,
            nearest: false,
            wind: [[0.0; 4]; 2],
            target: None,
            gpu,
        }
    }

    /// Draws `scene` at `width` x `height` pixels and returns the texture it is in.
    pub fn draw(&mut self, scene: &DrawnScene, view_proj: Mat4, width: u32, height: u32, background: Color32) -> TextureId {
        self.resize(width.clamp(1, MAX_SIDE), height.clamp(1, MAX_SIDE));
        for drawn in &scene.meshes {
            self.upload(&drawn.mesh);
            if let Some(texture) = &drawn.texture {
                self.bind(texture);
            }
            if VegetationRenderer::draws(drawn) {
                // as in `bind`
                let picture = drawn
                    .texture
                    .as_ref()
                    .map_or(&self.white_view, |x| unsafe { &*(x.view() as *const wgpu::TextureView) });
                self.vegetation
                    .prepare(&self.gpu.device, drawn, picture, &self.sampler, self.frame);
            }
        }
        let now = self.frame;
        self.meshes.retain(|_, x| x.3 + KEPT_FOR > now);
        self.textures.retain(|_, x| x.2 + KEPT_FOR > now);
        self.frame += 1;

        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        self.vegetation
            .begin(queue, view_proj, self.light, self.wind, now.saturating_sub(KEPT_FOR));
        let (to_light, colour) = self.light;
        let light = to_light.into_iter().chain([0.0]).chain(colour).chain([0.0]);
        queue.write_buffer(&self.camera, 0, &bytes(view_proj.to_cols_array().into_iter().chain(light)));
        let instances = scene.meshes.iter().flat_map(|x| {
            let options = [if x.lit { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0];
            x.matrix.into_iter().chain([x.tint, options]).flatten()
        });
        let instances = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scene instances"),
            contents: &bytes(instances),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let Some((_, _, [color, resolved, depth], id)) = &self.target else { return TextureId::default() };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("scene") });
        {
            let clear = egui::Rgba::from(background);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color,
                    resolve_target: Some(resolved),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear.r() as f64,
                            g: clear.g() as f64,
                            b: clear.b() as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            for (i, drawn) in scene.meshes.iter().enumerate() {
                let Some((_, vertices, indices, _)) = self.meshes.get(&Arc::as_ptr(&drawn.mesh)) else { continue };
                pass.set_vertex_buffer(0, vertices.slice(..));
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                let (range, instance) = (0..drawn.mesh.indices.len() as u32, i as u32..i as u32 + 1);
                if VegetationRenderer::draws(drawn) && self.vegetation.set(&mut pass, drawn) {
                    pass.set_vertex_buffer(2, instances.slice(..));
                    pass.draw_indexed(range, 0, instance);
                    continue;
                }
                pass.set_pipeline(if drawn.vegetation.is_some() { &self.both_sides } else { &self.pipeline });
                pass.set_bind_group(0, &self.camera_group, &[]);
                let texture = drawn
                    .texture
                    .as_ref()
                    .and_then(|x| self.textures.get(&x.view()))
                    .map_or(&self.white, |x| &x.1);
                pass.set_bind_group(1, texture, &[]);
                pass.set_vertex_buffer(1, instances.slice(..));
                pass.draw_indexed(range, 0, instance);
            }
        }
        queue.submit([encoder.finish()]);
        *id
    }

    /// The light it draws with: the way to it and its colour.
    pub fn set_light(&mut self, light: Option<([f32; 3], [f32; 3])>) {
        self.light = light.unwrap_or(LIGHT);
    }

    /// The wind vegetation sways in, as `ViewOptions::wind`.
    pub fn set_wind(&mut self, wind: [[f32; 4]; 2]) {
        self.wind = wind;
    }

    /// Shows the frame without smoothing, for one drawn small and scaled up.
    pub fn set_nearest(&mut self, nearest: bool) {
        if nearest != self.nearest {
            self.nearest = nearest;
            // registered again with the other filter on the next draw
            if let Some((_, _, _, id)) = self.target.take() {
                self.gpu.renderer.write().free_texture(&id);
            }
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        if self
            .target
            .as_ref()
            .is_some_and(|(w, h, ..)| (*w, *h) == (width, height))
        {
            return;
        }
        let device = &self.gpu.device;
        let view = |format, sample_count, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("scene target"),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let views = [view(COLOR, SAMPLES, wgpu::TextureUsages::empty()), view(COLOR, 1, wgpu::TextureUsages::TEXTURE_BINDING), view(DEPTH, SAMPLES, wgpu::TextureUsages::empty())];
        let mut egui = self.gpu.renderer.write();
        let filter = if self.nearest { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear };
        let id = match self.target.take() {
            Some((.., id)) => {
                egui.update_egui_texture_from_wgpu_texture(device, &views[1], filter, id);
                id
            }
            None => egui.register_native_texture(device, &views[1], filter),
        };
        drop(egui);
        self.target = Some((width, height, views, id));
    }

    fn upload(&mut self, mesh: &Arc<MeshData>) {
        let device = &self.gpu.device;
        let uploaded = self.meshes.entry(Arc::as_ptr(mesh)).or_insert_with(|| {
            let buffer = |contents: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("scene mesh"), contents, usage });
            let vertices = mesh
                .vertices
                .iter()
                .flat_map(|x| x.position.into_iter().chain(x.normal).chain(x.uv));
            // an index past the end would read what is not there
            let last = mesh.vertices.len() as u32;
            let indices: Vec<u8> = mesh
                .indices
                .iter()
                .map(|&i| if i < last { i } else { 0 })
                .flat_map(u32::to_ne_bytes)
                .collect();
            (mesh.clone(), buffer(&bytes(vertices), wgpu::BufferUsages::VERTEX), buffer(&indices, wgpu::BufferUsages::INDEX), 0)
        });
        uploaded.3 = self.frame;
    }

    fn bind(&mut self, texture: &GpuTexture) {
        let (device, layout, sampler) = (&self.gpu.device, &self.texture_layout, &self.sampler);
        let bound = self.textures.entry(texture.view()).or_insert_with(|| {
            // the engine stamp is checked, not wgpu itself: both have to come from the one lock file, as a game does
            let view = unsafe { &*(texture.view() as *const wgpu::TextureView) };
            (texture.clone(), bind_texture(device, layout, sampler, view), 0)
        });
        bound.2 = self.frame;
    }
}

impl Drop for SceneRenderer {
    fn drop(&mut self) {
        if let Some((.., id)) = &self.target {
            self.gpu.renderer.write().free_texture(id);
        }
    }
}

fn bind_texture(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, view: &wgpu::TextureView) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene texture"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn bytes(numbers: impl IntoIterator<Item = f32>) -> Vec<u8> {
    numbers.into_iter().flat_map(f32::to_ne_bytes).collect()
}
