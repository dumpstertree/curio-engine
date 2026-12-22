use crate::AmbientLightSettings;
use bytemuck::{Pod, Zeroable};
use curio_core::{ExtensionsF32, Services};
use egui_wgpu::wgpu::{BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingType, Buffer, BufferBindingType, BufferDescriptor, BufferUsages, ShaderStages};
use serde::{Deserialize, Serialize};
use std::{hash::Hash, num::NonZeroU64};

// CPU-side light types for your ECS
#[derive(Clone, Copy, Default, Hash, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum LightType {
    #[default]
    Point, // uses position + radius/falloff in params
    Directional, // uses direction vector
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct DrawCallLight {
    pub light_type: LightType,
    pub position: [f32; 3],  // world-space (ignored for directional)
    pub direction: [f32; 3], // for directional lights (should be normalized)
    pub color: [f32; 3],
    pub intensity: f32,
    pub radius: f32, // for point lights (falloff)
    /// How fast a point light dims with distance: 1 is the default curve, higher is a tighter pool, 0 only fades at the radius.
    #[serde(default = "default_falloff")]
    pub falloff: f32,
    /// A point light that asks for a shadow; the renderer gives one to the nearest few (`SysRecordPointShadows`).
    #[serde(default)]
    pub cast_shadows: bool,
    /// Set by the renderer each frame: the light's layer in the seat's point shadow atlas, or -1 for no shadow.
    #[serde(default = "default_shadow_layer")]
    pub shadow_layer: i32,
    /// Set by the renderer each frame: how strongly the shadow applies (0 to 1), so a light leaving the budget fades out.
    #[serde(default)]
    pub shadow_strength: f32,
}
fn default_falloff() -> f32 {
    1.0
}
fn default_shadow_layer() -> i32 {
    -1
}
impl Default for DrawCallLight {
    fn default() -> Self {
        Self {
            light_type: LightType::default(),
            position: [0.0; 3],
            direction: [0.0; 3],
            color: [0.0; 3],
            intensity: 0.0,
            radius: 0.0,
            falloff: default_falloff(),
            cast_shadows: false,
            shadow_layer: default_shadow_layer(),
            shadow_strength: 0.0,
        }
    }
}
impl Eq for DrawCallLight {}
impl Hash for DrawCallLight {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.light_type.hash(state);
        self.position[0].hash(state);
        self.position[1].hash(state);
        self.position[2].hash(state);
        self.direction[0].hash(state);
        self.direction[1].hash(state);
        self.direction[2].hash(state);
        self.color[0].hash(state);
        self.color[1].hash(state);
        self.color[2].hash(state);
        self.intensity.hash(state);
        self.radius.hash(state);
        self.falloff.hash(state);
        self.cast_shadows.hash(state);
        self.shadow_layer.hash(state);
        self.shadow_strength.hash(state);
    }
}

// GPU-safe layout (matches WGSL struct below).
// Make each light take 4 vec4 (16 bytes * 4 = 64 bytes) for simple alignment.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GpuLight {
    pub position: [f32; 4],         // xyz = position, w = light_type (0=dir,1=point)
    pub color_intensity: [f32; 4],  // rgb = color, a = intensity
    pub direction_radius: [f32; 4], // xyz = direction, w = radius (for point)
    pub params: [f32; 4],           // x = falloff (for point), y = shadow atlas layer (-1 none), z = shadow strength, w unused
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GpuLightArray {
    // pack num_lights into x of first vec4; rest unused
    pub count: [u32; MAX_LIGHTS],
    // followed by array of lights
    // NOTE: actual buffer size will be: 16 (count) + MAX_LIGHTS * 64
    // Represented here as zero-length for convenience (we write bytes directly).
}

pub const MAX_LIGHTS: usize = 16;

// after the 16-byte header and every light slot: rgb = ambient colour, a = strength
const AMBIENT_OFFSET: u64 = 16 + 64 * MAX_LIGHTS as u64;

pub struct LightSystem {
    pub buffer: Buffer,
    pub bind_group: BindGroup,
    pub bind_group_layout: BindGroupLayout,
}
impl LightSystem {
    /// Create a LightSystem: allocates uniform buffer sized for MAX_LIGHTS and creates bind group layout.
    pub fn new() -> Self {
        let device = Services::get().gpu.device();

        // 16-byte header, MAX_LIGHTS lights of 64 bytes, then the ambient vec4
        let size = AMBIENT_OFFSET + 16;

        // Create uniform buffer
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Light Uniform Buffer"),
            size,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Bind group layout: binding 0 = uniform buffer
        let bind_group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Light Bind Group Layout"),
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: Some(NonZeroU64::new(size).unwrap()),
                },
                count: None,
            }],
        });

        // Bind group
        let bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Light Bind Group"),
            layout: &bind_group_layout,
            entries: &[BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });

        Self { buffer, bind_group, bind_group_layout }
    }

    /// Write lights to GPU buffer. Call each frame before drawing 3D.
    pub fn update(&self, sun: &DrawCallLight, lights: &[DrawCallLight], ambient: &AmbientLightSettings) {
        let queue = Services::get().gpu.queue();
        // the buffer holds MAX_LIGHTS slots and the sun owns the first, so at
        // most MAX_LIGHTS - 1 context lights fit
        let n = lights.len().min(MAX_LIGHTS - 1);

        // Header: first 16 bytes. First u32 = count — the sun plus whatever
        // lights this frame's context actually holds
        let mut bytes: Vec<u8> = Vec::new(); //Vec::with_capacity(16 + 64 * MAX_LIGHTS);
        bytes.extend(&((1u32 + n as u32).to_le_bytes()));
        bytes.extend(&[0u8; 12]); // padding to 16 bytes

        Self::add_light(sun, &mut bytes);
        // Serialize each light
        for light in lights.iter().take(n) {
            Self::add_light(light, &mut bytes);
        }

        queue.write_buffer(&self.buffer, 0, &bytes);

        let ambient = [ambient.color.as_r_01(), ambient.color.as_g_01(), ambient.color.as_b_01(), ambient.strength];
        queue.write_buffer(&self.buffer, AMBIENT_OFFSET, bytemuck::bytes_of(&ambient));
    }

    fn add_light(l: &DrawCallLight, bytes: &mut Vec<u8>) {
        let mut g = GpuLight::zeroed();

        // position.xyz ; w = light type (0 = dir, 1 = point)
        g.position[0..3].copy_from_slice(&l.position);
        g.position[3] = match l.light_type {
            LightType::Directional => 0.0,
            LightType::Point => 1.0,
        };

        // color.rgb + intensity
        g.color_intensity[0..3].copy_from_slice(&l.color);
        g.color_intensity[3] = l.intensity;

        // direction.xyz + radius in w
        g.direction_radius[0..3].copy_from_slice(&l.direction);
        g.direction_radius[3] = l.radius;

        g.params[0] = l.falloff;
        g.params[1] = if l.light_type == LightType::Point { l.shadow_layer as f32 } else { -1.0 };
        g.params[2] = l.shadow_strength;
        bytes.extend_from_slice(bytemuck::bytes_of(&g));
    }
}
