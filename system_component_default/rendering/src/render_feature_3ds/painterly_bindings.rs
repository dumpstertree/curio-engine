use crate::render_feature_3ds::painterly_uniform::PainterlyUniform;
use curio_core::Services;
use egui_wgpu::wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, Buffer, BufferBindingType, BufferDescriptor, BufferUsages, Device, SamplerBindingType, ShaderStages, TextureSampleType, TextureViewDimension,
};
use ext_rendering::{Material, Mesh, PainterlySettings};
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

// a group with the mesh and material it was made for, so a reused address is never mistaken for them
type CachedGroup = (Weak<Mesh>, Weak<Material>, BindGroup);

// past this many cached groups, the ones whose mesh or material is gone are dropped
const PRUNE_AT: usize = 256;

/// Group 0 of the painterly pipeline: the material's tint and palette, the shared look settings, and the mesh's stroke volumes.
/// It is per mesh and material, since the volumes belong to the mesh.
pub struct PainterlyBindings {
    pub layout: BindGroupLayout,
    settings: Buffer,
    groups: HashMap<(usize, usize), CachedGroup>,
}

impl PainterlyBindings {
    pub fn new(device: &Device) -> PainterlyBindings {
        let uniform = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture = |binding, view_dimension, filterable| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                multisampled: false,
                view_dimension,
                sample_type: TextureSampleType::Float { filterable },
            },
            count: None,
        };
        let sampler = |binding, kind| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(kind),
            count: None,
        };
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Painterly Layout"),
            entries: &[
                uniform(0),
                texture(1, TextureViewDimension::D2, true),
                sampler(2, SamplerBindingType::Filtering),
                uniform(3),
                uniform(4),
                texture(5, TextureViewDimension::D3, true),
                sampler(6, SamplerBindingType::Filtering),
                texture(7, TextureViewDimension::D3, false),
                sampler(8, SamplerBindingType::NonFiltering),
            ],
        });
        let settings = device.create_buffer(&BufferDescriptor {
            label: Some("Painterly Settings"),
            size: std::mem::size_of::<PainterlyUniform>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = PainterlyBindings { layout, settings, groups: HashMap::new() };
        bindings.write_settings(&PainterlySettings::default());
        bindings
    }

    pub fn write_settings(&self, settings: &PainterlySettings) {
        Services::get()
            .gpu
            .queue()
            .write_buffer(&self.settings, 0, bytemuck::cast_slice(&[PainterlyUniform::new(settings)]));
    }

    pub fn bind_group(&mut self, device: &Device, mesh: &Arc<Mesh>, material: &Arc<Material>) -> &BindGroup {
        if self.groups.len() > PRUNE_AT {
            self.groups
                .retain(|_, (mesh, material, _)| mesh.strong_count() > 0 && material.strong_count() > 0);
        }
        let key = (Arc::as_ptr(mesh) as usize, Arc::as_ptr(material) as usize);
        let fresh = self
            .groups
            .get(&key)
            .is_some_and(|(m, t, _)| m.upgrade().is_some_and(|m| Arc::ptr_eq(&m, mesh)) && t.upgrade().is_some_and(|t| Arc::ptr_eq(&t, material)));
        if !fresh {
            let group = self.create(device, mesh, material);
            self.groups
                .insert(key, (Arc::downgrade(mesh), Arc::downgrade(material), group));
        }
        &self.groups[&key].2
    }

    fn create(&self, device: &Device, mesh: &Mesh, material: &Material) -> BindGroup {
        let paint = mesh.paint();
        let palette = material.texture_or_none(0);
        // a material built without a tint slot still needs binding 0, so it gets this white one
        let white;
        let tint = match material.color_buffer(0) {
            Some(buffer) => buffer,
            None => {
                white = egui_wgpu::wgpu::util::DeviceExt::create_buffer_init(
                    device,
                    &egui_wgpu::wgpu::util::BufferInitDescriptor {
                        label: Some("Painterly White Tint"),
                        contents: bytemuck::cast_slice(&[1.0f32; 4]),
                        usage: BufferUsages::UNIFORM,
                    },
                );
                &white
            }
        };
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("Painterly Group"),
            layout: &self.layout,
            entries: &[
                BindGroupEntry { binding: 0, resource: tint.as_entire_binding() },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::TextureView(&palette.view),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::Sampler(&palette.sampler),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: self.settings.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: paint.bounds_buffer.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::TextureView(&paint.normal_volume),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: BindingResource::Sampler(&paint.normal_sampler),
                },
                BindGroupEntry {
                    binding: 7,
                    resource: BindingResource::TextureView(&paint.uv_volume),
                },
                BindGroupEntry {
                    binding: 8,
                    resource: BindingResource::Sampler(&paint.uv_sampler),
                },
            ],
        })
    }
}
