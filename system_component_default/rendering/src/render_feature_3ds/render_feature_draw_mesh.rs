use crate::{camera_rendering_components::CameraRenderingComponents, render_feature_3d::RenderFeature3D, render_feature_3ds::mesh_batch::MeshBatch};
use curio_core::{Ledger, Matrix4x4, PassCounts, Services, TextureAsset, Vector3};
use egui_wgpu::wgpu::{BindGroup, BindGroupLayout, BlendState, Buffer, BufferAddress, BufferDescriptor, BufferUsages, ColorTargetState, Device, Face, FragmentState, RenderPass, RenderPipeline, ShaderModule, VertexAttribute, VertexBufferLayout, VertexFormat, VertexStepMode};
use ext_rendering::{DrawCall, MaterialShader, SysRecordRendering, data::mesh::Vertex};
use lighting::{LightSystem, MAX_LIGHTS, SysRecordAmbient, SysRecordLights, SysRecordSun, visible_lights};
use std::{collections::HashMap, sync::Arc};

pub struct RenderFeatureDrawMesh {
    light_system: Vec<LightSystem>,
    pipeline_cache: HashMap<PipelineCacheKey, RenderPipeline>,
    // matrices, tints and capacity per camera, since every camera's writes land before the pass is submitted
    instance_buffers: Vec<Option<(Buffer, Buffer, usize)>>,
    // per-frame scratch, kept so it is cleared rather than reallocated each frame
    batch_index: HashMap<(usize, usize), usize>,
    batches: Vec<MeshBatch>,
    order: Vec<usize>,
    visible: Vec<Matrix4x4>,
    // a run of one draw call's visible matrices: start in `visible`, count, batch and tint
    segments: Vec<(usize, usize, usize, InstanceTint)>,
    matrices: Vec<Matrix4x4>,
    tints: Vec<InstanceTint>,
}

// one rgba tint per instance, beside the matrix buffer, which the material shaders read at location 9, then how far it is
// faded in, which only the vegetation shader reads, at 10
type InstanceTint = [f32; 5];

const INSTANCE_TINT_ATTRIBUTES: [VertexAttribute; 2] = [
    VertexAttribute {
        offset: 0,
        shader_location: 9,
        format: VertexFormat::Float32x4,
    },
    VertexAttribute {
        offset: 16,
        shader_location: 10,
        format: VertexFormat::Float32,
    },
];

fn instance_tint_desc() -> VertexBufferLayout<'static> {
    VertexBufferLayout {
        array_stride: std::mem::size_of::<InstanceTint>() as BufferAddress,
        step_mode: VertexStepMode::Instance,
        attributes: &INSTANCE_TINT_ATTRIBUTES,
    }
}

// a mesh's box let out by how far wind may move it. It moves as far whichever way it goes, so a side that `matrix` makes
// shorter is let out by more
fn swayed_bounds((min, max): (Vector3, Vector3), sway: f32, matrix: &Matrix4x4) -> (Vector3, Vector3) {
    if sway <= 0.0 {
        return (min, max);
    }
    let size = [0, 1, 2].map(|i| {
        let [x, y, z, _] = matrix.model[i];
        (x * x + y * y + z * z).sqrt()
    });
    let largest = size[0].max(size[1]).max(size[2]);
    let [x, y, z] = size.map(|x| sway * largest / x.max(1e-6));
    let out = Vector3::new(x, y, z);
    (min - out, max + out)
}

#[derive(Hash, PartialEq, Eq)]
struct PipelineCacheKey {
    shader: MaterialShader,
    wireframe: bool,
}

impl RenderFeatureDrawMesh {
    pub fn new() -> Box<RenderFeatureDrawMesh> {
        let b = Box::new(RenderFeatureDrawMesh {
            light_system: Vec::new(),
            pipeline_cache: HashMap::default(),
            instance_buffers: Vec::new(),
            batch_index: HashMap::default(),
            batches: Vec::new(),
            order: Vec::new(),
            visible: Vec::new(),
            segments: Vec::new(),
            matrices: Vec::new(),
            tints: Vec::new(),
        });

        b
    }

    fn draw_all_mesh(&mut self, ledger: &mut Ledger, device: &Device, render_pass: &mut RenderPass, camera: &CameraRenderingComponents, camera_index: usize, shadow_system_bind_group_layout: &BindGroupLayout, shadow_system_bind_group: &BindGroup) {
        let state_draws = ledger.read::<SysRecordRendering>();
        self.batch_index.clear();
        self.batches.clear();
        self.order.clear();
        self.visible.clear();
        self.segments.clear();

        let frustrum = camera.frustrum(camera_index);
        let eye = camera.view_position(camera_index);
        let mut culled_instances = 0;
        let visible = &mut self.visible;
        // appends the draw call's visible matrices to `visible`: (start, count, squared distance of the nearest)
        let mut cull = |draw_call: &DrawCall| -> (usize, usize, f32) {
            let bounds = draw_call.mesh.bounds();
            let sway = if draw_call.materials.shader_kind() == MaterialShader::Vegetation { draw_call.mesh.sway_reach() } else { 0.0 };
            let start = visible.len();
            let mut nearest = f32::INFINITY;
            for m in &draw_call.matrix {
                let (bounds_min, bounds_max) = swayed_bounds(bounds, sway, m);
                if frustrum
                    .as_ref()
                    .is_some_and(|frustrum| !frustrum.intersects_aabb(bounds_min, bounds_max, m))
                {
                    continue;
                }
                let d = m.extract_position() - eye;
                nearest = nearest.min(Vector3::dot(d, d));
                visible.push(*m);
            }
            let count = visible.len() - start;
            culled_instances += draw_call.matrix.len() - count;
            (start, count, nearest)
        };
        let tint_of = |draw_call: &DrawCall| -> InstanceTint { [draw_call.tint.as_r_01(), draw_call.tint.as_g_01(), draw_call.tint.as_b_01(), draw_call.tint.as_a_01(), draw_call.fade] };
        let new_batch = |draw_call: &DrawCall, nearest: f32| MeshBatch {
            mesh: draw_call.mesh.clone(),
            material: draw_call.materials.clone(),
            count: 0,
            nearest,
            first: 0,
            filled: 0,
        };

        for draw_call in &state_draws.draw_calls {
            let (start, count, nearest) = cull(draw_call);
            if count == 0 {
                continue;
            }
            let key = (Arc::as_ptr(&draw_call.mesh) as usize, Arc::as_ptr(&draw_call.materials) as usize);
            let batches = &mut self.batches;
            let index = *self.batch_index.entry(key).or_insert_with(|| {
                batches.push(new_batch(draw_call, f32::INFINITY));
                batches.len() - 1
            });
            let batch = &mut self.batches[index];
            batch.count += count;
            batch.nearest = batch.nearest.min(nearest);
            self.segments
                .push((start, count, index, tint_of(draw_call)));
        }
        let skybox = state_draws.skybox.as_ref().and_then(|sky| {
            let (start, count, _) = cull(sky);
            (count > 0).then(|| {
                let mut batch = new_batch(sky, f32::INFINITY);
                batch.count = count;
                self.batches.push(batch);
                self.segments
                    .push((start, count, self.batches.len() - 1, tint_of(sky)));
                self.batches.len() - 1
            })
        });
        drop(state_draws);

        // shader, then material, then front to back; every mesh appears once per material, so the mesh only breaks ties
        let batches = &self.batches;
        self.order
            .extend((0..batches.len()).filter(|&i| Some(i) != skybox));
        self.order.sort_unstable_by(|&a, &b| {
            let (a, b) = (&batches[a], &batches[b]);
            let key = |batch: &MeshBatch| (batch.material.shader_kind(), Arc::as_ptr(&batch.material) as usize);
            key(a)
                .cmp(&key(b))
                .then(a.nearest.total_cmp(&b.nearest))
                .then((Arc::as_ptr(&a.mesh) as usize).cmp(&(Arc::as_ptr(&b.mesh) as usize)))
        });
        // the skybox goes last so the depth test rejects every pixel the opaque geometry already covers
        self.order.extend(skybox);

        let mut total_instances = 0;
        for &index in &self.order {
            self.batches[index].first = total_instances;
            total_instances += self.batches[index].count;
        }
        ledger.write::<SysRecordRendering>(|x| {
            x.drawn_instances = total_instances;
            x.culled_instances = culled_instances;
        });
        if total_instances == 0 {
            return;
        }

        // gather every batch's instances in draw order, so each buffer takes a single write
        self.matrices.clear();
        self.matrices.resize(total_instances, Matrix4x4::default());
        self.tints.clear();
        self.tints.resize(total_instances, [0.0; 5]);
        for &(start, count, index, tint) in &self.segments {
            let batch = &mut self.batches[index];
            let at = batch.first + batch.filled;
            self.matrices[at..at + count].copy_from_slice(&self.visible[start..start + count]);
            self.tints[at..at + count].fill(tint);
            batch.filled += count;
        }

        self.ensure_instance_buffers(device, camera_index, total_instances);
        let (instance_buffer, tint_buffer, _) = self.instance_buffers[camera_index].as_ref().unwrap();
        let queue = Services::get().gpu.queue();
        queue.write_buffer(instance_buffer, 0, bytemuck::cast_slice(&self.matrices));
        queue.write_buffer(tint_buffer, 0, bytemuck::cast_slice(&self.tints));

        // state that holds for the whole camera: draws pick their instances by first_instance
        render_pass.set_vertex_buffer(1, instance_buffer.slice(..));
        render_pass.set_vertex_buffer(2, tint_buffer.slice(..));
        render_pass.set_bind_group(1, &camera.camera_bind_group, &[(256 * camera_index).try_into().unwrap()]);
        render_pass.set_bind_group(2, &self.light_system[camera_index].bind_group, &[]);
        render_pass.set_bind_group(3, shadow_system_bind_group, &[]);

        let mut last_shader: Option<MaterialShader> = None;
        let mut last_material: Option<usize> = None;
        let mut last_mesh: Option<usize> = None;
        for &index in &self.order {
            let MeshBatch { mesh, material, count, first, .. } = &self.batches[index];
            let shader = material.shader_kind();
            let material_id = Arc::as_ptr(material) as usize;
            let mesh_id = Arc::as_ptr(mesh) as usize;

            if last_shader != Some(shader) {
                let rp = self
                    .pipeline_cache
                    .entry(PipelineCacheKey { shader, wireframe: false })
                    .or_insert_with(|| {
                        RenderFeatureDrawMesh::get_render_pipeline(
                            &camera.camera_bind_group_layout,
                            &material.get_combined_binding_group().1,
                            &self.light_system[camera_index].bind_group_layout,
                            shadow_system_bind_group_layout,
                            device,
                            material.shader(),
                            shader,
                            false,
                        )
                    });
                render_pass.set_pipeline(rp);
                last_shader = Some(shader);
            }
            if last_material != Some(material_id) {
                render_pass.set_bind_group(0, &material.get_combined_binding_group().0, &[]);
                last_material = Some(material_id);
            }
            if last_mesh != Some(mesh_id) {
                render_pass.set_vertex_buffer(0, mesh.get_vertex_buffer_for_device().slice(..));
                render_pass.set_index_buffer(mesh.get_index_buffer_for_device().slice(..), egui_wgpu::wgpu::IndexFormat::Uint32);
                last_mesh = Some(mesh_id);
            }

            let (first, count) = (*first as u32, *count as u32);
            render_pass.draw_indexed(0..(mesh.indicies.len() as u32), 0, first..first + count);
            PassCounts::count("mesh", mesh.indicies.len() as u32, count);
        }
    }

    fn ensure_instance_buffers(&mut self, device: &Device, camera_index: usize, count: usize) {
        if self.instance_buffers.len() <= camera_index {
            self.instance_buffers.resize_with(camera_index + 1, || None);
        }
        if self.instance_buffers[camera_index]
            .as_ref()
            .is_some_and(|(_, _, capacity)| *capacity >= count)
        {
            return;
        }
        // grow geometrically, so a scene that slowly adds instances does not reallocate every frame
        let capacity = count.next_power_of_two();
        let instance_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Instance Buffer"),
            size: (capacity * std::mem::size_of::<Matrix4x4>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let tint_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Instance Tint Buffer"),
            size: (capacity * std::mem::size_of::<InstanceTint>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.instance_buffers[camera_index] = Some((instance_buffer, tint_buffer, capacity));
    }

    fn get_render_pipeline(
        camera_bind: &BindGroupLayout,
        diffuse_bind_layout: &BindGroupLayout,
        // color_bind_layout: &BindGroupLayout,
        light_bind_layout: &BindGroupLayout,
        shadow_bind_layout: &BindGroupLayout,
        // config: &SurfaceConfiguration,
        device: &Device,
        shader: Arc<ShaderModule>,
        kind: MaterialShader,
        wireframe: bool,
    ) -> RenderPipeline {
        let pipeline_layout = device.create_pipeline_layout(&egui_wgpu::wgpu::PipelineLayoutDescriptor {
            label: Some("Render Pipeline Layout"),
            bind_group_layouts: &[
                diffuse_bind_layout, // group 0
                camera_bind,         // group 1 (camera UB, which now includes tint)
                light_bind_layout,   // group 2
                shadow_bind_layout,  // group 3
                                     // color_bind_layout,
            ],
            push_constant_ranges: &[],
        });

        device.create_render_pipeline(&egui_wgpu::wgpu::RenderPipelineDescriptor {
            label: Some("Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: egui_wgpu::wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), Matrix4x4::desc(), instance_tint_desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(ColorTargetState {
                    format: curio_core::Gpu::SCENE_COLOR_FORMAT,
                    blend: Some(BlendState::REPLACE),
                    write_mask: egui_wgpu::wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: egui_wgpu::wgpu::PrimitiveState {
                topology: egui_wgpu::wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: egui_wgpu::wgpu::FrontFace::Ccw,
                // both faces of a leaf are drawn from one set of triangles
                cull_mode: (kind != MaterialShader::Vegetation).then_some(Face::Back),
                polygon_mode: if wireframe { egui_wgpu::wgpu::PolygonMode::Line } else { egui_wgpu::wgpu::PolygonMode::Fill },
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(egui_wgpu::wgpu::DepthStencilState {
                format: TextureAsset::DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: egui_wgpu::wgpu::CompareFunction::Less,
                stencil: egui_wgpu::wgpu::StencilState::default(),
                bias: egui_wgpu::wgpu::DepthBiasState::default(),
            }),
            multisample: egui_wgpu::wgpu::MultisampleState { count: 1, mask: !0, alpha_to_coverage_enabled: false },
            multiview: None,
            cache: None,
        })
    }
}

impl RenderFeature3D for RenderFeatureDrawMesh {
    fn render(&mut self, ledger: &mut Ledger, render_pass: &mut RenderPass, camera: &CameraRenderingComponents, camera_index: usize, shadow_system_bind_group_layout: &BindGroupLayout, shadow_system_bind_group: &BindGroup) {
        while self.light_system.len() <= camera_index {
            self.light_system.push(LightSystem::new());
        }

        // the sun owns the first slot
        let (lights, culled_lights) = visible_lights(&ledger.read::<SysRecordLights>().all_lights, camera.frustrum(camera_index), camera.view_position(camera_index), MAX_LIGHTS - 1);
        self.light_system[camera_index].update(&ledger.read::<SysRecordSun>().get_draw_call(), &lights, &ledger.read::<SysRecordAmbient>().settings);
        ledger.write::<SysRecordLights>(|x| {
            x.visible_lights = lights.len();
            x.culled_lights = culled_lights;
        });

        let s = Services::get();
        // let config = s.gpu.config();
        let device = s.gpu.device();

        self.draw_all_mesh(ledger, device, render_pass, camera, camera_index, shadow_system_bind_group_layout, shadow_system_bind_group);
    }

    fn clear(&mut self, ledger: &mut Ledger) {
        ledger.write::<SysRecordRendering>(|x| x.draw_calls.clear());
        ledger.write::<SysRecordLights>(|x| x.all_lights.clear());
    }
}
