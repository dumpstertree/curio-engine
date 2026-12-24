use curio_core::{Services, TextureAsset};
use egui_wgpu::wgpu::{BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingResource, BindingType, SamplerBindingType, ShaderStages, TextureSampleType, TextureViewDimension};
use ext_rendering::DrawCall;
use std::collections::HashMap;
use std::sync::Arc;

// a texture no caster has used for this many frames gives up its bind group
const KEPT_FOR: u64 = 120;

/// What shadow passes need to cut a caster's shadow out by its picture, as a leaf card's: the texture's bind group.
pub struct CutoutShadows {
    /// Group 1 of the cut out shadow pipelines: the texture and its sampler.
    pub layout: BindGroupLayout,
    groups: HashMap<*const TextureAsset, (Arc<TextureAsset>, BindGroup, u64)>,
    frame: u64,
}

impl CutoutShadows {
    pub fn new() -> CutoutShadows {
        let device = Services::get().gpu.device();
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shadow.cutout.layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        multisampled: false,
                        view_dimension: TextureViewDimension::D2,
                        sample_type: TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        CutoutShadows { layout, groups: HashMap::new(), frame: 0 }
    }

    /// The picture a caster's shadow is cut out by: its material's diffuse texture, when the material asks for it.
    pub fn texture_of(draw_call: &DrawCall) -> Option<&Arc<TextureAsset>> {
        draw_call
            .materials
            .cutout_shadows
            .then(|| draw_call.materials.texture("diffuse"))
            .flatten()
    }

    /// Makes the bind group for `texture` if it has none, and keeps it for this frame.
    pub fn prepare(&mut self, texture: &Arc<TextureAsset>) {
        let frame = self.frame;
        let layout = &self.layout;
        let entry = self.groups.entry(Arc::as_ptr(texture)).or_insert_with(|| {
            let group = Services::get()
                .gpu
                .device()
                .create_bind_group(&BindGroupDescriptor {
                    label: Some("shadow.cutout.bind_group"),
                    layout,
                    entries: &[
                        BindGroupEntry {
                            binding: 0,
                            resource: BindingResource::TextureView(&texture.view),
                        },
                        BindGroupEntry {
                            binding: 1,
                            resource: BindingResource::Sampler(&texture.sampler),
                        },
                    ],
                });
            (texture.clone(), group, frame)
        });
        entry.2 = frame;
    }

    pub fn group(&self, texture: *const TextureAsset) -> Option<&BindGroup> {
        self.groups.get(&texture).map(|(_, group, _)| group)
    }

    /// Lets go of the textures no caster used for a while.
    pub fn end_frame(&mut self) {
        let frame = self.frame;
        self.groups
            .retain(|_, (_, _, used)| *used + KEPT_FOR > frame);
        self.frame += 1;
    }
}
