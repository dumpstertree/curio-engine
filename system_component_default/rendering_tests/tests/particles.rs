//! Particles on a real device (lavapipe is enough): SysRecordParticleDraws is drawn after the meshes, blended, and hidden behind nearer meshes.
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_particles::{ParticleBillboard, ParticleBlend, ParticleDrawCall, ParticleSheet, SysRecordParticleDraws};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::Arc;

const SIZE: (u32, u32) = (256, 128);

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
                label: Some("particles test"),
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

fn stand_up_services(device: &'static Device, queue: &'static Queue) {
    let services: *mut Services = Box::into_raw(Box::new(Services {
        logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
        assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
        gpu: Gpu {
            device: device as *const Device as *const (),
            queue: queue as *const Queue as *const (),
            capture_texture: std::ptr::null(),
            capture_width: SIZE.0,
            capture_height: SIZE.1,
        },
        fixed_delta_time: 0.0,
    }));
    Services::set(services);
}

// a material on a white texture with a white tint, so it draws at full brightness
fn white_material(shader_module_path: &str) -> Arc<Material> {
    let json = format!(r#"{{"shader_module_path":"{shader_module_path}","textures":[{{"label":"diffuse"}}],"colors":[{{"label":"tint"}}]}}"#);
    let mut material = Material::new("particles test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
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

fn at(x: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, 0.0, 4.0), Quaternion::identity(), Vector3::new(2.0, 2.0, 1.0))
}

// renders one frame and reads it back as rgba8; Err(message) on a validation error
fn render_and_read(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue) -> Result<Vec<u8>, String> {
    let (width, height) = SIZE;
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("particles test") });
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

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * SIZE.0 + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

// one particle of `size` at `position`; no texture, so it draws as a soft round dot
fn particle(blend: ParticleBlend, billboard: ParticleBillboard, position: Vector3, size: f32, color: Color) -> ParticleDrawCall {
    ParticleDrawCall {
        texture: None,
        blend,
        billboard,
        stretch: 0.1,
        sheet: None,
        positions: vec![position],
        velocities: vec![Vector3::new(0.0, 2.0, 0.0)],
        sizes: vec![size],
        rotations: vec![0.0],
        colors: vec![color],
        frames: vec![0],
    }
}

fn brightness(p: [u8; 4]) -> u32 {
    p[0] as u32 + p[1] as u32 + p[2] as u32
}

#[test]
fn particles_blend_over_the_scene_and_hide_behind_nearer_meshes() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the particles test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);

    let mesh = quad();
    let unlit = white_material("shader_module_unlit");
    let mut frame = |ledgers: &mut Vec<Ledger>, with_mesh: bool, particles: Vec<ParticleDrawCall>, label: &str| {
        ledgers[0].write::<SysRecordRendering>(|x| {
            x.draw_calls.clear();
            if with_mesh {
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(mesh.clone(), unlit.clone(), at(0.0), Color::white(), false));
            }
        });
        ledgers[0].write::<SysRecordParticleDraws>(|d| d.draw_calls = particles);
        render_and_read(&mut graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"))
    };
    let (cx, cy) = (SIZE.0 / 2, SIZE.1 / 2);
    let centre = Vector3::new(0.0, 0.0, 4.0);
    let red = Color::new_01(1.0, 0.0, 0.0, 1.0);

    let empty = frame(&mut ledgers, false, vec![], "empty");
    let additive = frame(&mut ledgers, false, vec![particle(ParticleBlend::Additive, ParticleBillboard::Camera, centre, 1.5, Color::white())], "additive");
    assert!(
        brightness(pixel(&additive, cx, cy)) > brightness(pixel(&empty, cx, cy)) + 60,
        "an additive particle did not brighten the centre: {:?} vs {:?}",
        pixel(&additive, cx, cy),
        pixel(&empty, cx, cy)
    );
    assert_eq!(pixel(&additive, 2, 2), pixel(&empty, 2, 2), "the particle reached the corner");

    let alpha = frame(&mut ledgers, false, vec![particle(ParticleBlend::Alpha, ParticleBillboard::Camera, centre, 1.5, red)], "alpha");
    let p = pixel(&alpha, cx, cy);
    assert!(p[0] > p[1] + 60 && p[0] > p[2] + 60, "an alpha red particle did not tint the centre red: {:?}", p);

    let mesh_only = frame(&mut ledgers, true, vec![], "mesh only");
    let behind = frame(&mut ledgers, true, vec![particle(ParticleBlend::Alpha, ParticleBillboard::Camera, Vector3::new(0.0, 0.0, 6.0), 1.5, red)], "particle behind mesh");
    assert_eq!(pixel(&behind, cx, cy), pixel(&mesh_only, cx, cy), "a particle behind the mesh showed through it");
    let in_front = frame(&mut ledgers, true, vec![particle(ParticleBlend::Alpha, ParticleBillboard::Camera, Vector3::new(0.0, 0.0, 3.0), 0.8, red)], "particle in front of mesh");
    let p = pixel(&in_front, cx, cy);
    assert!(p[0] > p[1] + 60, "a particle in front of the mesh was hidden: {:?}", p);

    // the other billboards, a flipbook and a missing texture (it falls back to white) all draw without validation errors
    let mut others = vec![
        particle(ParticleBlend::Additive, ParticleBillboard::Velocity, centre, 0.5, Color::white()),
        particle(ParticleBlend::Alpha, ParticleBillboard::Flat, Vector3::new(0.0, -1.0, 4.0), 1.0, Color::white()),
    ];
    let mut sheet = particle(ParticleBlend::Alpha, ParticleBillboard::Camera, centre, 0.5, Color::white());
    sheet.texture = Some(31999);
    sheet.sheet = Some(ParticleSheet { columns: 2, rows: 2, fps: 0.0, random_start: false });
    sheet.frames = vec![3];
    others.push(sheet);
    frame(&mut ledgers, false, others, "billboards");
    let cleared = frame(&mut ledgers, false, vec![], "cleared");
    assert!(cleared == empty, "a frame without particles still showed some");
}
