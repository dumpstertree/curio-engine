use curio_core::Shaders;
use curio_editor_api::{DrawnMesh, DrawnVegetation, GpuTexture};
use egui_wgpu::wgpu::{self, util::DeviceExt};
use glam::Mat4;
use std::collections::HashMap;
use std::sync::Arc;

// the scene's own lamp and fill (`scene.wgsl`), so leaves stand in the light the rest does
const LAMP: f32 = 0.65;
const FILL: f32 = 0.5;
// the most lights the shader's buffer holds
const LIGHTS: usize = 16;

/// A mesh's vegetation on the GPU, kept together with the data and picture its key is the addresses of.
type Bound = (Arc<DrawnVegetation>, Option<GpuTexture>, wgpu::Buffer, wgpu::BindGroup, u64);
type Key = (*const DrawnVegetation, Option<*const ()>);

/// Draws leaves and the like with the engine's own vegetation shader, in the scene's light and with no shadows.
pub struct VegetationRenderer {
    pipeline: wgpu::RenderPipeline,
    white: wgpu::Buffer,
    camera: wgpu::Buffer,
    lights: wgpu::Buffer,
    camera_group: wgpu::BindGroup,
    light_group: wgpu::BindGroup,
    shadow_group: wgpu::BindGroup,
    bound: HashMap<Key, Bound>,
}

impl VegetationRenderer {
    pub fn new(device: &wgpu::Device, color: wgpu::TextureFormat, depth: wgpu::TextureFormat, samples: u32) -> VegetationRenderer {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene vegetation"),
            source: wgpu::ShaderSource::Wgsl(Shaders::vegetation_source().into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene vegetation"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: 32,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 3 => Float32x2],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: 24,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![2 => Float32x4, 4 => Float32x2],
                    },
                    // the scene's own instances: what it has as `lit` is 1, and so all of the mesh is drawn
                    wgpu::VertexBufferLayout {
                        array_stride: 96,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32],
                    },
                ],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(color.into())],
            }),
            multiview: None,
            cache: None,
        });
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let filled = |label, numbers: &[f32]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: &bytes(numbers),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        };
        let camera = buffer("scene vegetation camera", 128, wgpu::BufferUsages::UNIFORM);
        let lights = buffer("scene vegetation light", (16 + LIGHTS * 64 + 16) as u64, wgpu::BufferUsages::STORAGE);
        let group = |index, entries: &[wgpu::BindGroupEntry]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene vegetation"),
                layout: &pipeline.get_bind_group_layout(index),
                entries,
            })
        };
        // it puts every place outside the shadow map, where nothing is in shadow
        let mut nowhere = [0.0; 16];
        nowhere[12] = 3.0;
        nowhere[15] = 1.0;
        let nowhere = filled("scene no shadow", &nowhere);
        let shadow_map = |dimension| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("scene no shadow"),
                    size: wgpu::Extent3d::default(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Depth32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor { dimension: Some(dimension), ..Default::default() })
        };
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        VegetationRenderer {
            camera_group: group(1, &[entry(0, camera.as_entire_binding())]),
            light_group: group(2, &[entry(0, lights.as_entire_binding())]),
            shadow_group: group(
                3,
                &[
                    entry(0, nowhere.as_entire_binding()),
                    entry(1, wgpu::BindingResource::TextureView(&shadow_map(wgpu::TextureViewDimension::D2))),
                    entry(2, wgpu::BindingResource::Sampler(&compare)),
                    entry(3, wgpu::BindingResource::TextureView(&shadow_map(wgpu::TextureViewDimension::D2Array))),
                ],
            ),
            white: filled("scene vegetation tint", &[1.0; 4]),
            camera,
            lights,
            pipeline,
            bound: HashMap::new(),
        }
    }

    /// Whether this draws `drawn` and not the scene itself: plain colours take no light, and so none through.
    pub fn draws(drawn: &DrawnMesh) -> bool {
        let whole = |x: &Arc<DrawnVegetation>| x.weights.len() == drawn.mesh.vertices.len();
        drawn.lit && drawn.vegetation.as_ref().is_some_and(whole)
    }

    /// Sets what holds for a whole frame, and lets go of what was drawn before the frame `oldest`.
    pub fn begin(&mut self, queue: &wgpu::Queue, view_proj: Mat4, (to_light, colour): ([f32; 3], [f32; 3]), wind: [[f32; 4]; 2], oldest: u64) {
        self.bound.retain(|_, x| x.4 >= oldest);
        // the eye is what the projection has no place on the screen for
        let eye = view_proj.inverse() * glam::Vec4::Z;
        let eye = eye.truncate() / if eye.w.abs() > 1e-12 { eye.w } else { 1e-12 };
        let mut camera = vec![eye.x, eye.y, eye.z, 1.0];
        camera.extend(view_proj.to_cols_array());
        camera.extend([0.0; 4]);
        camera.extend(wind.concat());
        queue.write_buffer(&self.camera, 0, &bytes(&camera));
        let mut lights = vec![0.0; 4 + LIGHTS * 16 + 4];
        lights[0] = f32::from_bits(1);
        lights[8..12].copy_from_slice(&[colour[0], colour[1], colour[2], LAMP]);
        // light travels the other way
        lights[12..15].copy_from_slice(&to_light.map(|x| -x));
        lights[4 + LIGHTS * 16..].copy_from_slice(&[1.0, 1.0, 1.0, FILL]);
        queue.write_buffer(&self.lights, 0, &bytes(&lights));
    }

    /// Uploads what `drawn` needs, before the pass. `picture` is its texture's view, or a white one.
    pub fn prepare(&mut self, device: &wgpu::Device, drawn: &DrawnMesh, picture: &wgpu::TextureView, sampler: &wgpu::Sampler, frame: u64) {
        let Some(vegetation) = &drawn.vegetation else { return };
        let bound = self.bound.entry(key(drawn, vegetation)).or_insert_with(|| {
            let buffer = |contents: &[f32], usage| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("scene vegetation"),
                    contents: &bytes(contents),
                    usage,
                })
            };
            // the shader's table has a fixed size, whatever a plugin gave
            let mut layers = vegetation.layers.concat().concat();
            layers.resize(32 * 16, 0.0);
            let layers = buffer(&layers, wgpu::BufferUsages::UNIFORM);
            let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scene vegetation"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    entry(0, self.white.as_entire_binding()),
                    entry(1, wgpu::BindingResource::TextureView(picture)),
                    entry(2, wgpu::BindingResource::Sampler(sampler)),
                    entry(3, layers.as_entire_binding()),
                ],
            });
            (vegetation.clone(), drawn.texture.clone(), buffer(&vegetation.weights.concat(), wgpu::BufferUsages::VERTEX), group, 0)
        });
        bound.4 = frame;
    }

    /// Sets everything but the mesh's own vertices, in slot 0, and its indices; its instances go in slot 2.
    pub fn set(&self, pass: &mut wgpu::RenderPass, drawn: &DrawnMesh) -> bool {
        let Some((_, _, weights, group, _)) = drawn
            .vegetation
            .as_ref()
            .and_then(|x| self.bound.get(&key(drawn, x)))
        else {
            return false;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_bind_group(1, &self.camera_group, &[]);
        pass.set_bind_group(2, &self.light_group, &[]);
        pass.set_bind_group(3, &self.shadow_group, &[]);
        pass.set_vertex_buffer(1, weights.slice(..));
        true
    }
}

fn key(drawn: &DrawnMesh, vegetation: &Arc<DrawnVegetation>) -> Key {
    (Arc::as_ptr(vegetation), drawn.texture.as_ref().map(|x| x.view()))
}

fn bytes(numbers: &[f32]) -> Vec<u8> {
    numbers.iter().flat_map(|x| x.to_ne_bytes()).collect()
}
