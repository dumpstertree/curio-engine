use crate::cutout_shadows::CutoutShadows;
use crate::gpu_pass_timer::GpuPassTimer;
use curio_core::{FrustrumPlanes, Matrix4x4, PassCounts, Services, TextureAsset, Vector3};
use egui_wgpu::wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindingResource, Buffer, BufferBinding, BufferDescriptor, BufferUsages, CommandEncoder, Extent3d, IndexFormat, LoadOp, Operations, RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipeline, StoreOp, Texture, TextureAspect,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor, TextureViewDimension,
};
use ext_rendering::{DrawCall, Mesh};
use lighting::DrawCallLight;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::sync::Arc;

/// Each cube face's forward, up and right; face `i` sits at column `i % 3`, row `i / 3` of its layer. `lit.wgsl` mirrors this table.
pub const POINT_SHADOW_FACES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
    ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
    ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
    ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
    ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]),
];
// one face's uniform (view_proj, then light position and radius) at a 256 byte aligned dynamic offset
pub const POINT_SHADOW_FACE_SIZE: u64 = 80;
const FACE_STRIDE: u64 = 256;

// a caster's mesh, the picture its shadow is cut out by if any, and where it is
type Caster<'a> = (&'a Arc<Mesh>, Option<&'a Arc<TextureAsset>>, Matrix4x4);

/// One seat's point light shadows: a depth array with a layer per shadowed light, each layer its six cube faces in a
/// 3x2 grid holding distance to the light over its radius. A layer is redrawn only when its light or casters change.
pub struct PointShadowAtlas {
    pub resolution: u32,
    pub layers: usize,
    /// Changes whenever the texture is recreated, so bind groups over `array_view` know to rebuild.
    pub generation: u64,
    _texture: Texture,
    layer_views: Vec<TextureView>,
    pub array_view: TextureView,
    face_buffer: Buffer,
    face_bind_group: BindGroup,
    instance_buffer: Option<(Buffer, usize)>,
    // what each layer was last drawn with: its light and casters' hash
    contents: Vec<Option<u64>>,
}

impl PointShadowAtlas {
    pub fn new(resolution: u32, layers: usize, generation: u64, face_layout: &BindGroupLayout) -> PointShadowAtlas {
        let device = Services::get().gpu.device();
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("point shadow atlas"),
            size: Extent3d {
                width: resolution * 3,
                height: resolution * 2,
                depth_or_array_layers: layers as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Depth32Float,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let layer_views = (0..layers as u32)
            .map(|layer| {
                texture.create_view(&TextureViewDescriptor {
                    label: Some("point shadow layer"),
                    dimension: Some(TextureViewDimension::D2),
                    aspect: TextureAspect::DepthOnly,
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let array_view = texture.create_view(&TextureViewDescriptor {
            label: Some("point shadow atlas view"),
            dimension: Some(TextureViewDimension::D2Array),
            aspect: TextureAspect::DepthOnly,
            ..Default::default()
        });
        let face_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("point shadow faces"),
            size: FACE_STRIDE * 6 * layers as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let face_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("point shadow face bind group"),
            layout: face_layout,
            entries: &[egui_wgpu::wgpu::BindGroupEntry {
                binding: 0,
                resource: BindingResource::Buffer(BufferBinding {
                    buffer: &face_buffer,
                    offset: 0,
                    size: NonZeroU64::new(POINT_SHADOW_FACE_SIZE),
                }),
            }],
        });
        PointShadowAtlas {
            resolution,
            layers,
            generation,
            _texture: texture,
            layer_views,
            array_view,
            face_buffer,
            face_bind_group,
            instance_buffer: None,
            contents: vec![None; layers],
        }
    }

    /// Gives each light in `shadowed` a layer (setting its `shadow_layer`), keeping the layer that already holds its
    /// light and casters, and draws only the rest. Returns how many lights were drawn.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, encoder: &mut CommandEncoder, pipelines: (&RenderPipeline, &RenderPipeline), cutout: &mut CutoutShadows, seat: usize, lights: &mut [DrawCallLight], shadowed: &[usize], draw_calls: &[DrawCall], timer: &mut GpuPassTimer) -> usize {
        // each light's casters: every caster instance whose box reaches into the cube around the light
        let reach: Vec<(u64, Vec<Caster>)> = shadowed
            .iter()
            .map(|&i| self.casters_in_reach(&lights[i], draw_calls))
            .collect();

        let mut claimed = vec![false; self.layers];
        let mut layer_of: Vec<Option<usize>> = vec![None; shadowed.len()];
        for (n, (key, _)) in reach.iter().enumerate() {
            if let Some(layer) = (0..self.layers).find(|&layer| !claimed[layer] && self.contents[layer] == Some(*key)) {
                claimed[layer] = true;
                layer_of[n] = Some(layer);
            }
        }
        let mut to_draw = Vec::new();
        for n in 0..shadowed.len() {
            if layer_of[n].is_some() {
                continue;
            }
            let Some(layer) = (0..self.layers).find(|&layer| !claimed[layer]) else {
                continue;
            };
            claimed[layer] = true;
            layer_of[n] = Some(layer);
            self.contents[layer] = Some(reach[n].0);
            to_draw.push((n, layer));
        }
        for (n, &i) in shadowed.iter().enumerate() {
            lights[i].shadow_layer = layer_of[n].map_or(-1, |layer| layer as i32);
        }
        if to_draw.is_empty() {
            return 0;
        }

        // every face's casters, batched by mesh, gathered so the instance buffer takes one write
        let queue = Services::get().gpu.queue();
        let mut matrices: Vec<Matrix4x4> = Vec::new();
        // per drawn light, per face: (mesh, cut out picture, first instance, count)
        let mut draws: Vec<[Vec<(&Arc<Mesh>, Option<&Arc<TextureAsset>>, usize, usize)>; 6]> = Vec::new();
        for &(n, layer) in &to_draw {
            let light = &lights[shadowed[n]];
            let mut faces: [Vec<(&Arc<Mesh>, Option<&Arc<TextureAsset>>, usize, usize)>; 6] = Default::default();
            for (face, batches) in faces.iter_mut().enumerate() {
                let view_proj = Self::face_view_proj(light, face);
                let mut uniform = [0.0f32; 20];
                for (column, values) in view_proj.model.iter().enumerate() {
                    uniform[column * 4..column * 4 + 4].copy_from_slice(values);
                }
                uniform[16..19].copy_from_slice(&light.position);
                uniform[19] = light.radius;
                queue.write_buffer(&self.face_buffer, (layer * 6 + face) as u64 * FACE_STRIDE, bytemuck::cast_slice(&uniform));

                let frustrum = FrustrumPlanes::from_view_proj(view_proj.model);
                let mut by_mesh: HashMap<(*const Mesh, Option<*const TextureAsset>), Vec<Matrix4x4>> = HashMap::new();
                let mut order: Vec<(&Arc<Mesh>, Option<&Arc<TextureAsset>>)> = Vec::new();
                for (mesh, texture, matrix) in &reach[n].1 {
                    let (bounds_min, bounds_max) = mesh.bounds();
                    if !frustrum.intersects_aabb(bounds_min, bounds_max, matrix) {
                        continue;
                    }
                    by_mesh
                        .entry((Arc::as_ptr(mesh), texture.map(Arc::as_ptr)))
                        .or_insert_with(|| {
                            order.push((mesh, *texture));
                            Vec::new()
                        })
                        .push(*matrix);
                }
                // solid casters first, so the pipeline changes once a face
                order.sort_by_key(|(_, texture)| texture.is_some());
                for (mesh, texture) in order {
                    let instances = &by_mesh[&(Arc::as_ptr(mesh), texture.map(Arc::as_ptr))];
                    if let Some(texture) = texture {
                        cutout.prepare(texture);
                    }
                    batches.push((mesh, texture, matrices.len(), instances.len()));
                    matrices.extend_from_slice(instances);
                }
            }
            draws.push(faces);
        }
        self.ensure_instance_buffer(matrices.len());
        if let Some((buffer, _)) = &self.instance_buffer {
            if !matrices.is_empty() {
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&matrices));
            }
        }

        let size = self.resolution as f32;
        for ((_, layer), faces) in to_draw.iter().zip(draws.iter()) {
            let label = format!("point shadow seat {} layer {}", seat, layer);
            let timestamp_writes = timer.pass(&label);
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some(&label),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.layer_views[*layer],
                    depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes,
                occlusion_query_set: None,
            });
            let Some((instance_buffer, _)) = &self.instance_buffer else {
                continue;
            };
            for (face, batches) in faces.iter().enumerate() {
                if batches.is_empty() {
                    continue;
                }
                pass.set_pipeline(pipelines.0);
                pass.set_viewport((face % 3) as f32 * size, (face / 3) as f32 * size, size, size, 0.0, 1.0);
                pass.set_bind_group(0, &self.face_bind_group, &[((layer * 6 + face) as u64 * FACE_STRIDE) as u32]);
                let mut cut = false;
                for (mesh, texture, first, count) in batches {
                    if let Some(group) = texture.and_then(|x| cutout.group(Arc::as_ptr(x))) {
                        if !cut {
                            pass.set_pipeline(pipelines.1);
                            cut = true;
                        }
                        pass.set_bind_group(1, group, &[]);
                    }
                    pass.set_vertex_buffer(0, mesh.get_vertex_buffer_for_device().slice(..));
                    pass.set_vertex_buffer(1, instance_buffer.slice(..));
                    pass.set_index_buffer(mesh.get_index_buffer_for_device().slice(..), IndexFormat::Uint32);
                    pass.draw_indexed(0..(mesh.indicies.len() as u32), 0, *first as u32..(*first + *count) as u32);
                    PassCounts::count("shadow", mesh.indicies.len() as u32, *count as u32);
                }
            }
        }
        to_draw.len()
    }

    // the casters whose boxes reach into the cube around the light, and a hash of them with the light and resolution
    fn casters_in_reach<'a>(&self, light: &DrawCallLight, draw_calls: &'a [DrawCall]) -> (u64, Vec<Caster<'a>>) {
        let [x, y, z] = light.position;
        let r = light.radius;
        let cube = FrustrumPlanes::from_view_proj(Matrix4x4::orthographic_lh_zo(x - r, x + r, y - r, y + r, z - r, z + r).model);
        let mut hasher = DefaultHasher::new();
        light.position.map(f32::to_bits).hash(&mut hasher);
        light.radius.to_bits().hash(&mut hasher);
        self.resolution.hash(&mut hasher);
        let mut casters = Vec::new();
        for draw_call in draw_calls.iter().filter(|draw_call| draw_call.cast_shadow) {
            let (bounds_min, bounds_max) = draw_call.mesh.bounds();
            for matrix in &draw_call.matrix {
                if !cube.intersects_aabb(bounds_min, bounds_max, matrix) {
                    continue;
                }
                (Arc::as_ptr(&draw_call.mesh) as usize).hash(&mut hasher);
                draw_call.mesh.indicies.len().hash(&mut hasher);
                matrix.hash(&mut hasher);
                let texture = CutoutShadows::texture_of(draw_call);
                texture.map(Arc::as_ptr).hash(&mut hasher);
                casters.push((&draw_call.mesh, texture, *matrix));
            }
        }
        (hasher.finish(), casters)
    }

    /// The 90 degree view-projection of one cube face, out to the light's radius.
    pub fn face_view_proj(light: &DrawCallLight, face: usize) -> Matrix4x4 {
        let (forward, up, right) = POINT_SHADOW_FACES[face];
        let (forward, up, right) = (Vector3::new(forward[0], forward[1], forward[2]), Vector3::new(up[0], up[1], up[2]), Vector3::new(right[0], right[1], right[2]));
        let eye = Vector3::new(light.position[0], light.position[1], light.position[2]);
        let far = light.radius.max(1e-3);
        let near = (far * 0.01).min(0.05);
        // depth runs near to far over 0..1 like perspective_lh_zo; the stored depth is rewritten as linear distance anyway
        let a = far / (far - near);
        let b = -near * a;
        let mut model = [[0.0; 4]; 4];
        for axis in 0..3 {
            let (f, u, r) = ([forward.x, forward.y, forward.z][axis], [up.x, up.y, up.z][axis], [right.x, right.y, right.z][axis]);
            model[axis] = [r, u, a * f, f];
        }
        let (fe, ue, re) = (Vector3::dot(forward, eye), Vector3::dot(up, eye), Vector3::dot(right, eye));
        model[3] = [-re, -ue, -a * fe + b, -fe];
        Matrix4x4::from_raw(model)
    }

    // grows by powers of two, so a scene whose caster count drifts settles on one buffer
    fn ensure_instance_buffer(&mut self, count: usize) {
        if count == 0
            || self
                .instance_buffer
                .as_ref()
                .is_some_and(|(_, capacity)| *capacity >= count)
        {
            return;
        }
        let capacity = count.next_power_of_two().max(64);
        let buffer = Services::get()
            .gpu
            .device()
            .create_buffer(&BufferDescriptor {
                label: Some("point shadow instances"),
                size: (capacity * std::mem::size_of::<Matrix4x4>()) as u64,
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        self.instance_buffer = Some((buffer, capacity));
    }
}
