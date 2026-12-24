use crate::cutout_shadows::CutoutShadows;
use crate::gpu_pass_timer::GpuPassTimer;
use crate::point_shadow_system::PointShadowSystem;
use crate::render_feature_3d::Viewport;
use crate::shadow_map::ShadowMap;
use camera::SysRecordCamera;
use camera::camera_snapshot::CameraSnapshot;
use cgmath::SquareMatrix;
use curio_core::{GraphicsMapping, Ledger, Matrix4x4, Services, Vector2, Vector3, Vector4};
use ext_rendering::data::mesh::Vertex;
use ext_rendering::{DrawCall, SysRecordRendering};
use lighting::SysRecordSun;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::sync::Arc;

use egui_wgpu::wgpu::{
    AddressMode, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, BufferBindingType, CommandEncoder, CompareFunction, DepthBiasState, FilterMode, RenderPipeline, Sampler, SamplerBindingType,
    SamplerDescriptor, ShaderStages, TextureFormat, TextureSampleType, TextureViewDimension,
};

pub const SHADOW_SIZE: u32 = 2048;
/// How far from the camera shadows reach when the sun's `shadow_distance` is not set.
pub const DEFAULT_SHADOW_DISTANCE: f32 = 20.0;
// casters this far toward the sun beyond the shadowed area still reach the map
const SHADOW_CASTER_REACH: f32 = 200.0;
// map 0 is never drawn: its matrix puts every point outside the map, so seats without shadows sample it as fully lit
const NO_SHADOW_MAP: usize = 0;

/// The sun's shadow maps. Each seat's map is fitted to its camera; seats whose light matrix and casters match share
/// one map, and a map whose light matrix and casters are unchanged since it was drawn is reused without drawing.
pub struct ShadowSystem {
    pub shadow_pipeline: RenderPipeline,
    // for casters whose material cuts their shadow out by its picture
    cutout_pipeline: RenderPipeline,
    cutout: CutoutShadows,
    sampler: Sampler,
    maps: Vec<ShadowMap>,
    // which map each seat samples, from the last frame
    seat_maps: Vec<usize>,

    point: PointShadowSystem,
    // each seat's 3D pass bind group (its sun map and point shadow atlas), with the map and atlas generation it was built for
    lit_bind_groups: Vec<Option<((usize, u64), BindGroup)>>,

    // kept layouts so caller can include the sampling layout in main pipeline creation
    pub bind_group_layout: BindGroupLayout,              // sampling layout
    pub light_matrix_bind_group_layout: BindGroupLayout, // matrix layout
    /// The 3D pass's shadow layout: the sun's sampling bindings, then the point shadow atlas at binding 3.
    pub lit_bind_group_layout: BindGroupLayout,
}

impl ShadowSystem {
    pub fn new() -> Self {
        let s = Services::get();
        let device = s.gpu.device();

        let matrix_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shadow.matrix.layout"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX, // vertex shader only for depth pass
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(std::mem::size_of::<Matrix4x4>() as u64),
                },
                count: None,
            }],
        });

        let sun_entries = [
            // 0 = matrix (also needed for sampling shader)
            BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(std::mem::size_of::<Matrix4x4>() as u64),
                },
                count: None,
            },
            // 1 = depth texture (shadow map)
            BindGroupLayoutEntry {
                binding: 1,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Texture {
                    multisampled: false,
                    view_dimension: TextureViewDimension::D2,
                    sample_type: TextureSampleType::Depth,
                },
                count: None,
            },
            // 2 = comparison sampler
            BindGroupLayoutEntry {
                binding: 2,
                visibility: ShaderStages::FRAGMENT,
                ty: BindingType::Sampler(SamplerBindingType::Comparison),
                count: None,
            },
        ];
        let sampling_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shadow.sampling.layout"),
            entries: &sun_entries,
        });
        let point_atlas_entry = BindGroupLayoutEntry {
            binding: 3,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                multisampled: false,
                view_dimension: TextureViewDimension::D2Array,
                sample_type: TextureSampleType::Depth,
            },
            count: None,
        };
        let lit_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shadow.lit.layout"),
            entries: &[sun_entries[0], sun_entries[1], sun_entries[2], point_atlas_entry],
        });

        let shadow_shader = device.create_shader_module(egui_wgpu::wgpu::ShaderModuleDescriptor {
            label: Some("shadow shader"),
            source: egui_wgpu::wgpu::ShaderSource::Wgsl(include_str!("shadow_pass.wgsl").into()),
        });

        let shadow_pipeline_layout = device.create_pipeline_layout(&egui_wgpu::wgpu::PipelineLayoutDescriptor {
            label: Some("shadow pipeline layout"),
            bind_group_layouts: &[&matrix_layout], // IMPORTANT: only matrix layout here
            push_constant_ranges: &[],
        });

        let cutout = CutoutShadows::new();
        let cutout_shader = device.create_shader_module(egui_wgpu::wgpu::ShaderModuleDescriptor {
            label: Some("shadow cutout shader"),
            source: egui_wgpu::wgpu::ShaderSource::Wgsl(include_str!("shadow_pass_cutout.wgsl").into()),
        });
        let cutout_layout = device.create_pipeline_layout(&egui_wgpu::wgpu::PipelineLayoutDescriptor {
            label: Some("shadow cutout pipeline layout"),
            bind_group_layouts: &[&matrix_layout, &cutout.layout],
            push_constant_ranges: &[],
        });
        let cutout_pipeline = device.create_render_pipeline(&egui_wgpu::wgpu::RenderPipelineDescriptor {
            label: Some("shadow cutout pipeline"),
            layout: Some(&cutout_layout),
            vertex: egui_wgpu::wgpu::VertexState {
                module: &cutout_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), Matrix4x4::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(egui_wgpu::wgpu::FragmentState {
                module: &cutout_shader,
                entry_point: Some("fs_main"),
                targets: &[],
                compilation_options: Default::default(),
            }),
            primitive: egui_wgpu::wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(egui_wgpu::wgpu::DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: egui_wgpu::wgpu::CompareFunction::LessEqual,
                stencil: egui_wgpu::wgpu::StencilState::default(),
                bias: DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: egui_wgpu::wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let shadow_pipeline = device.create_render_pipeline(&egui_wgpu::wgpu::RenderPipelineDescriptor {
            label: Some("shadow pipeline"),
            layout: Some(&shadow_pipeline_layout),
            vertex: egui_wgpu::wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc(), Matrix4x4::desc()],
                compilation_options: Default::default(),
            },
            fragment: None, // depth-only pass
            primitive: egui_wgpu::wgpu::PrimitiveState {
                cull_mode: None, // ensure nothing gets culled
                ..Default::default()
            },
            depth_stencil: Some(egui_wgpu::wgpu::DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: egui_wgpu::wgpu::CompareFunction::LessEqual,
                stencil: egui_wgpu::wgpu::StencilState::default(),
                bias: DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: egui_wgpu::wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("shadow comparison sampler"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: FilterMode::Nearest,
            compare: Some(CompareFunction::LessEqual),
            lod_min_clamp: 0.0,
            lod_max_clamp: 100.0,
            ..Default::default()
        });

        let mut outside = Matrix4x4::zero();
        outside.model[3] = [3.0, 0.0, 0.0, 1.0];
        let no_shadow = ShadowMap::new(outside, &matrix_layout, &sampling_layout, &sampler);

        let point = PointShadowSystem::new(&cutout.layout);
        Self {
            shadow_pipeline,
            cutout_pipeline,
            cutout,
            sampler,
            maps: vec![no_shadow],
            seat_maps: Vec::new(),
            point,
            lit_bind_groups: Vec::new(),
            bind_group_layout: sampling_layout,
            light_matrix_bind_group_layout: matrix_layout,
            lit_bind_group_layout: lit_layout,
        }
    }

    /// Fits each seat's shadow map to its camera, then draws only the maps whose light matrix or casters changed.
    /// Each seat's `SysRecordRendering` gets the map it samples and that map's caster counts.
    /// Then shadows each seat's nearest shadow-casting point lights (`PointShadowSystem`).
    pub fn draw_seats(&mut self, encoder: &mut CommandEncoder, ledger: &mut [Ledger], graphics_mappings: &[GraphicsMapping], (width, height): (u32, u32), timer: &mut GpuPassTimer) {
        let viewports: Vec<Viewport> = (0..ledger.len())
            .map(|seat| match graphics_mappings.get(seat) {
                Some(mapping) => Viewport::new(Vector2::new(width as f32, height as f32), mapping.viewport_min, mapping.viewport_max),
                None => Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: width as f32,
                    height: height as f32,
                },
            })
            .collect();
        // seats with the same light matrix and casters form one group, drawn once into one map
        let mut groups: Vec<((Matrix4x4, u64), Vec<usize>)> = Vec::new();
        for (seat, seat_ledger) in ledger.iter().enumerate() {
            let viewport = &viewports[seat];
            let sun = seat_ledger.read::<SysRecordSun>();
            let camera = &seat_ledger.read::<SysRecordCamera>().cameras;
            let Some(light_view_proj) = Self::light_view_proj(&sun, camera, viewport.width, viewport.height) else {
                continue;
            };
            let key = (light_view_proj, Self::casters_hash(&seat_ledger.read::<SysRecordRendering>().draw_calls));
            match groups.iter_mut().find(|(group_key, _)| *group_key == key) {
                Some((_, seats)) => seats.push(seat),
                None => groups.push((key, vec![seat])),
            }
        }

        // a map already holding a group's contents is reused; the rest are drawn into a free map
        let mut claimed = vec![false; self.maps.len()];
        claimed[NO_SHADOW_MAP] = true;
        let mut group_maps: Vec<Option<usize>> = vec![None; groups.len()];
        for (group, (key, _)) in groups.iter().enumerate() {
            if let Some(map) = (0..self.maps.len()).find(|&map| !claimed[map] && self.maps[map].contents == Some(*key)) {
                claimed[map] = true;
                group_maps[group] = Some(map);
            }
        }
        let mut drawn_maps = Vec::new();
        for (group, ((light_view_proj, casters_hash), seats)) in groups.iter().enumerate() {
            if group_maps[group].is_some() {
                continue;
            }
            let first = seats[0];
            let previous = self
                .seat_maps
                .get(first)
                .copied()
                .filter(|&map| !claimed[map]);
            let map = match previous.or_else(|| (0..self.maps.len()).find(|&map| !claimed[map])) {
                Some(map) => map,
                None => {
                    self.maps
                        .push(ShadowMap::new(*light_view_proj, &self.light_matrix_bind_group_layout, &self.bind_group_layout, &self.sampler));
                    claimed.push(false);
                    self.maps.len() - 1
                }
            };
            claimed[map] = true;
            group_maps[group] = Some(map);
            drawn_maps.push(map);
            let label = format!("shadow seat {}", first);
            let timestamp_writes = timer.pass(&label);
            let draw_calls = &ledger[first].read::<SysRecordRendering>().draw_calls;
            self.maps[map].draw(encoder, (&self.shadow_pipeline, &self.cutout_pipeline), &mut self.cutout, &label, *light_view_proj, *casters_hash, draw_calls, timestamp_writes);
        }

        self.seat_maps = vec![NO_SHADOW_MAP; ledger.len()];
        for ((_, seats), map) in groups.iter().zip(group_maps) {
            for &seat in seats {
                self.seat_maps[seat] = map.unwrap_or(NO_SHADOW_MAP);
            }
        }
        for (seat, seat_ledger) in ledger.iter_mut().enumerate() {
            let map = self.seat_maps[seat];
            let shadow_map = &self.maps[map];
            let (drawn, culled, batches) = if map == NO_SHADOW_MAP { (0, 0, 0) } else { (shadow_map.drawn, shadow_map.culled, shadow_map.batches) };
            let map_drawn = map != NO_SHADOW_MAP && drawn_maps.contains(&map);
            seat_ledger.write::<SysRecordRendering>(|x| {
                x.shadow_map = map;
                x.shadow_map_drawn = map_drawn;
                x.shadow_drawn_instances = drawn;
                x.shadow_culled_instances = culled;
                x.shadow_batches = batches;
            });
        }

        for (seat, seat_ledger) in ledger.iter_mut().enumerate() {
            self.point
                .draw_seat(encoder, seat, seat_ledger, (viewports[seat].width, viewports[seat].height), &mut self.cutout, timer);
        }
        self.cutout.end_frame();
        self.lit_bind_groups.resize_with(ledger.len(), || None);
        let device = Services::get().gpu.device();
        for seat in 0..ledger.len() {
            let map = self.seat_maps[seat];
            let (atlas, generation) = self.point.atlas_view(seat);
            if self.lit_bind_groups[seat]
                .as_ref()
                .is_some_and(|(key, _)| *key == (map, generation))
            {
                continue;
            }
            let sun = &self.maps[map];
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("shadow.lit.bind_group"),
                layout: &self.lit_bind_group_layout,
                entries: &[
                    BindGroupEntry { binding: 0, resource: sun.buffer.as_entire_binding() },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(&sun.depth_view),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                    BindGroupEntry {
                        binding: 3,
                        resource: BindingResource::TextureView(atlas),
                    },
                ],
            });
            self.lit_bind_groups[seat] = Some(((map, generation), group));
        }
    }

    /// The sun's view-projection for a camera: an orthographic box around the camera's view out to the shadow distance,
    /// sized from a sphere so it keeps its size as the camera turns, and moved only in whole texels so edges hold still.
    /// None when the seat casts no shadows or its sun has no direction.
    fn light_view_proj(sun: &SysRecordSun, camera: &CameraSnapshot, width: f32, height: f32) -> Option<Matrix4x4> {
        let direction_length = sun.direction.magnitude();
        if !sun.cast_shadows || !direction_length.is_finite() || direction_length < 1e-6 {
            return None;
        }
        let direction = sun.direction * (1.0 / direction_length);
        // look_at needs an up that is not parallel to the sun, so a sun straight up or down uses forward
        let up = if direction.y.abs() > 0.99 { Vector3::forward() } else { Vector3::up() };
        let light_rotation = Matrix4x4::look_at(Vector3::zero(), direction, up);

        let corners = Self::view_corners(camera, width, height, if sun.shadow_distance > 0.0 { sun.shadow_distance } else { DEFAULT_SHADOW_DISTANCE })?;
        // the smallest sphere around the slice: centred on the view axis where near and far corners are equally far,
        // or on the far plane when the far corners alone decide it
        // near corners sit at even indices and far corners at odd ones
        let average = |first: usize| (0..4).fold(Vector3::zero(), |sum, i| sum + corners[first + i * 2]) * 0.25;
        let (near_center, far_center) = (average(0), average(1));
        let (near_half, far_half) = ((corners[0] - near_center).magnitude(), (corners[1] - far_center).magnitude());
        let length = (far_center - near_center).magnitude();
        let along = if length > 1e-6 { ((length * length + far_half * far_half - near_half * near_half) / (2.0 * length)).clamp(0.0, length) } else { 0.0 };
        let center = if length > 1e-6 { near_center + (far_center - near_center) * (along / length) } else { near_center };
        let radius = ((length - along) * (length - along) + far_half * far_half)
            .sqrt()
            .max((along * along + near_half * near_half).sqrt());
        // rounded up so float noise as the camera turns does not change the map's size
        let radius = ((radius * 16.0).ceil() / 16.0).max(1.0 / 16.0);

        let texel = radius * 2.0 / SHADOW_SIZE as f32;
        let light_center = light_rotation.multiply_vec4(Vector4::new(center.x, center.y, center.z, 1.0));
        let snap = |value: f32| (value / texel).floor() * texel;
        let (x, y, z) = (snap(light_center.x), snap(light_center.y), snap(light_center.z));
        let projection = Matrix4x4::orthographic_lh_zo(x - radius, x + radius, y - radius, y + radius, z - radius - SHADOW_CASTER_REACH, z + radius);
        Some(Matrix4x4::multiply(&projection, &light_rotation))
    }

    // the eight world-space corners of the camera's view from its near plane out to `distance`
    fn view_corners(camera: &CameraSnapshot, width: f32, height: f32, distance: f32) -> Option<[Vector3; 8]> {
        let view_proj: cgmath::Matrix4<f32> = camera
            .get_uniform(width.max(1.0) as i32, height.max(1.0) as i32)
            .view_proj
            .into();
        let inverse = view_proj.cast::<f64>()?.invert()?;
        // a near plane corner is at depth znear, so scaling its offset from the eye by distance / znear reaches that depth
        let scale = (distance.min(camera.zfar).max(camera.znear) / camera.znear) as f64;
        let eye = camera.position;
        let mut corners = [Vector3::zero(); 8];
        for (i, (x, y)) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .into_iter()
            .enumerate()
        {
            let p = inverse * cgmath::Vector4::new(x, y, 0.0, 1.0);
            if !p.w.is_finite() || p.w.abs() < 1e-12 {
                return None;
            }
            let near = Vector3::new((p.x / p.w) as f32, (p.y / p.w) as f32, (p.z / p.w) as f32);
            let offset = near - eye;
            corners[i * 2] = near;
            corners[i * 2 + 1] = Vector3::new(eye.x + (offset.x as f64 * scale) as f32, eye.y + (offset.y as f64 * scale) as f32, eye.z + (offset.z as f64 * scale) as f32);
        }
        corners
            .iter()
            .all(|c| c.x.is_finite() && c.y.is_finite() && c.z.is_finite())
            .then_some(corners)
    }

    // identifies the casters a map was drawn with: their meshes and every instance matrix, in order
    fn casters_hash(draw_calls: &[DrawCall]) -> u64 {
        let mut hasher = DefaultHasher::new();
        for draw_call in draw_calls.iter().filter(|draw_call| draw_call.cast_shadow) {
            (Arc::as_ptr(&draw_call.mesh) as usize).hash(&mut hasher);
            draw_call.mesh.hash(&mut hasher);
            draw_call.mesh.indicies.len().hash(&mut hasher);
            draw_call.matrix.hash(&mut hasher);
            CutoutShadows::texture_of(draw_call)
                .map(Arc::as_ptr)
                .hash(&mut hasher);
        }
        hasher.finish()
    }

    /// True when the seat sampled a drawn shadow map this frame, false when its sun casts no shadows.
    pub fn has_map(&self, seat: usize) -> bool {
        self.seat_maps
            .get(seat)
            .is_some_and(|&map| map != NO_SHADOW_MAP)
    }

    /// The bind group the 3D pass samples a seat's sun map and point shadows through (`lit_bind_group_layout`).
    pub fn lit_bind_group_for(&self, seat: usize) -> Option<&BindGroup> {
        self.lit_bind_groups
            .get(seat)
            .and_then(|group| group.as_ref())
            .map(|(_, group)| group)
    }

    /// The bind group the main pass samples a seat's shadow map through: the fully lit map for a seat without one.
    pub fn sampling_bind_group_for(&self, seat: usize) -> Option<&BindGroup> {
        let map = self.seat_maps.get(seat).copied().unwrap_or(NO_SHADOW_MAP);
        self.maps.get(map).map(|map| &map.sampling_bind_group)
    }
}
