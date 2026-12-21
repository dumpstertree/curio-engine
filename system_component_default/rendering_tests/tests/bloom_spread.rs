//! How the bloom pyramid's glow spreads, on a real device (lavapipe is enough): wide and smooth, steady under sub-pixel motion, the same at 720p and 1080p.
//! A test binary of its own, because the graphics read the gpu and the frame size from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordBloom, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::Arc;

// None when the machine has no adapter at all
fn device() -> Option<(&'static Device, &'static Queue)> {
    let instance = Instance::new(&InstanceDescriptor { backends: Backends::all(), ..Default::default() });
    let adapter = instance
        .request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .block_on()?;
    let (device, queue) = adapter
        .request_device(
            &DeviceDescriptor {
                label: Some("bloom spread test"),
                required_features: Features::empty(),
                required_limits: Limits::default(),
                memory_hints: Default::default(),
            },
            None,
        )
        .block_on()
        .ok()?;
    Some((Box::leak(Box::new(device)), Box::leak(Box::new(queue))))
}

// called again to change the frame size: the graphics rebuild their targets when it changes
fn stand_up_services(device: &'static Device, queue: &'static Queue, (width, height): (u32, u32)) {
    let services: *mut Services = Box::into_raw(Box::new(Services {
        logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
        assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
        gpu: Gpu {
            device: device as *const Device as *const (),
            queue: queue as *const Queue as *const (),
            capture_texture: std::ptr::null(),
            capture_width: width,
            capture_height: height,
        },
        fixed_delta_time: 0.0,
    }));
    Services::set(services);
}

// a material on a white texture with a white tint, so it draws at full brightness
fn white_material(shader_module_path: &str) -> Arc<Material> {
    let json = format!(r#"{{"shader_module_path":"{shader_module_path}","textures":[{{"label":"diffuse"}}],"colors":[{{"label":"tint"}}]}}"#);
    let mut material = Material::new("bloom spread test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
    material.set_texture_with_label(Some(Arc::new(TextureAsset::new_from_buffer(Some("white"), 1, 1, &[255, 255, 255, 255]))), "diffuse");
    material.finalize();
    Arc::new(material)
}

// a unit quad facing the camera from both sides, so culling cannot hide it
fn quad() -> Arc<Mesh> {
    let corners = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0, 1.0, 1.0, 1.0], [0.5, 0.5], [0.0, 0.0]))
        .collect();
    Arc::new(Mesh::new("quad".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()))
}

// a small square light at z 4, a few percent of the frame height across
fn at(x: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, 0.0, 4.0), Quaternion::identity(), Vector3::new(0.12, 0.12, 1.0))
}

// renders one frame and reads it back as rgba8; Err(message) on a validation error
fn render_and_read(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, (width, height): (u32, u32)) -> Result<Vec<u8>, String> {
    let output = device.create_texture(&TextureDescriptor {
        label: Some("swapchain stand-in"),
        size: Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let readback = device.create_buffer(&BufferDescriptor {
        label: Some("readback"),
        size: (width * height * 4) as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let view = output.create_view(&TextureViewDescriptor::default());
    device.push_error_scope(ErrorFilter::Validation);
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("bloom spread test") });
    graphics.render(&output, &view, &mut encoder, ledgers, &mut Vec::new());
    encoder.copy_texture_to_buffer(
        TexelCopyTextureInfo {
            texture: &output,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        TexelCopyBufferInfo {
            buffer: &readback,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
        },
        Extent3d { width, height, depth_or_array_layers: 1 },
    );
    queue.submit(std::iter::once(encoder.finish()));
    if let Some(error) = device.pop_error_scope().block_on() {
        return Err(error.to_string());
    }
    readback.slice(..).map_async(MapMode::Read, |_| {});
    device.poll(Maintain::Wait);
    let pixels = readback.slice(..).get_mapped_range().to_vec();
    Ok(pixels)
}

// luma of each pixel along the frame's middle row, 0..255
fn middle_row(pixels: &[u8], (width, height): (u32, u32)) -> Vec<f32> {
    let y = height / 2;
    (0..width)
        .map(|x| {
            let i = ((y * width + x) * 4) as usize;
            0.2126 * pixels[i] as f32 + 0.7152 * pixels[i + 1] as f32 + 0.0722 * pixels[i + 2] as f32
        })
        .collect()
}

struct Scene {
    graphics: Box<SystemComponentDefaultGraphics>,
    ledgers: Vec<Ledger>,
    device: &'static Device,
    queue: &'static Queue,
    mesh: Arc<Mesh>,
    unlit: Arc<Material>,
}

// the glow and the plain frame along the middle row
struct Glow {
    off: Vec<f32>,
    glow: Vec<f32>,
}

impl Scene {
    fn frame(&mut self, size: (u32, u32), x: f32, bloom: bool) -> Vec<f32> {
        stand_up_services(self.device, self.queue, size);
        // above the threshold of 1.0, as a lamp is, yet dim enough that its glow does not clip the 8-bit frame
        let emissive = Color::new_01(3.0, 3.0, 3.0, 1.0);
        let (mesh, unlit) = (self.mesh.clone(), self.unlit.clone());
        self.ledgers[0].write::<SysRecordRendering>(|r| {
            r.draw_calls.clear();
            r.draw_calls
                .push(DrawCall::draw_mesh_single(mesh, unlit, at(x), emissive, false));
        });
        self.ledgers[0].write::<SysRecordBloom>(|b| {
            b.enabled = bloom;
            // strong, so the falloff spans many 8-bit steps
            b.settings.intensity = 4.0;
        });
        let pixels = render_and_read(&mut self.graphics, &mut self.ledgers, self.device, self.queue, size).unwrap_or_else(|e| panic!("a {size:?} frame failed validation: {e}"));
        middle_row(&pixels, size)
    }

    fn glow(&mut self, size: (u32, u32), x: f32) -> Glow {
        let off = self.frame(size, x, false);
        let on = self.frame(size, x, true);
        let glow = on.iter().zip(&off).map(|(on, off)| on - off).collect();
        Glow { off, glow }
    }
}

impl Glow {
    // the first pixel right of the middle that the light does not cover
    fn edge(&self) -> usize {
        let mid = self.off.len() / 2;
        mid + self.off[mid..]
            .iter()
            .position(|l| *l < 250.0)
            .expect("the light reaches the frame's edge")
    }
    // glow at a distance right of the light's edge, as a share of the frame height
    fn at(&self, height: u32, share: f32) -> f32 {
        self.glow[self.edge() + (share * height as f32).round() as usize]
    }
    // the halo's light per lit pixel of the row, so a light that rasterises a pixel wider does not count as flicker
    fn per_lit_pixel(&self) -> f32 {
        let lit = self.off.iter().filter(|l| **l >= 250.0).count();
        self.glow.iter().sum::<f32>() / lit as f32
    }
}

#[test]
fn bloom_spreads_wide_smooth_and_steady() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the bloom spread test is skipped");
        return;
    };
    let hd = (1280, 720);
    let full_hd = (1920, 1080);
    stand_up_services(device, queue, hd);
    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);
    let mut scene = Scene {
        graphics,
        ledgers,
        device,
        queue,
        mesh: quad(),
        unlit: white_material("shader_module_unlit"),
    };

    // wide: a light about 2.5% of the height across still glows 5% of the height away
    let near = scene.glow(hd, 0.0);
    assert!(near.at(hd.1, 0.05) >= 4.0, "the glow does not reach 5% of the height: {}", near.at(hd.1, 0.05));

    // smooth: from 1% of the height out the glow only falls, and its slope changes by at most a few 8-bit steps a pixel, so no band or block edge
    let start = near.edge() + (0.01 * hd.1 as f32) as usize;
    let profile = &near.glow[start..start + (0.15 * hd.1 as f32) as usize];
    let slopes: Vec<f32> = profile.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(slopes.iter().all(|d| *d <= 0.0), "the glow rises again going out from the light: {profile:?}");
    let kink = slopes
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(kink <= 3.0, "the glow falls in steps (slope changes by {kink} at once): {profile:?}");

    // steady: the light slides 4 pixels in quarter-pixel steps; frames where it rasterises equally wide must glow alike
    let light = near.edge() - hd.0 as usize / 2;
    let world_per_pixel = 0.12 / (2.0 * light as f32);
    let mut sums: Vec<(usize, f32, f32)> = Vec::new();
    for i in 0..17 {
        let g = scene.glow(hd, i as f32 * 0.25 * world_per_pixel);
        let lit = g.off.iter().filter(|l| **l >= 250.0).count();
        sums.push((lit, g.glow.iter().sum(), g.at(hd.1, 0.02)));
    }
    for (lit, sum, at) in &sums {
        for (other_lit, other_sum, other_at) in &sums {
            if lit == other_lit {
                assert!((sum - other_sum).abs() <= 0.015 * sum, "the glow flickers as the light moves: {sums:?}");
            }
            assert!((at - other_at).abs() <= 2.0, "the glow 2% away flickers as the light moves: {sums:?}");
        }
    }

    // the same spread at both resolutions, measured in shares of the height
    let full = scene.glow(full_hd, 0.0);
    for share in [0.01, 0.02, 0.03, 0.05, 0.08, 0.1] {
        let (a, b) = (near.at(hd.1, share), full.at(full_hd.1, share));
        assert!((a - b).abs() <= 4.0_f32.max(0.12 * a), "at {share} of the height the glow is {a} at 720p but {b} at 1080p");
    }
}
