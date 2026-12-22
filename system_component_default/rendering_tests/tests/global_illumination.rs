//! Global illumination on a real device (lavapipe is enough): SysRecordGlobalIllumination bounces a lit wall's colour onto the dark floor beside it (f-khcu).
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordGlobalIllumination, SysRecordRendering,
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
    let features = adapter.features() & Features::TIMESTAMP_QUERY;
    let (device, queue) = adapter
        .request_device(
            &DeviceDescriptor {
                label: Some("global illumination test"),
                required_features: features,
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

// an unlit material on a white texture, so a pixel is exactly its draw call's tint
fn white_material(shader_module_path: &str) -> Arc<Material> {
    let json = format!(r#"{{"shader_module_path":"{shader_module_path}","textures":[{{"label":"diffuse"}}],"colors":[{{"label":"tint"}}]}}"#);
    let mut material = Material::new("global illumination test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
    material.set_texture_with_label(Some(Arc::new(TextureAsset::new_from_buffer(Some("white"), 1, 1, &[255, 255, 255, 255]))), "diffuse");
    material.finalize();
    Arc::new(material)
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("global illumination test") });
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

// a quad through four corners, wound both ways so culling cannot hide it
fn quad(corners: [[f32; 3]; 4]) -> Arc<Mesh> {
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0, 1.0, 1.0, 1.0], [0.5, 0.5], [0.0, 0.0]))
        .collect();
    Arc::new(Mesh::new("quad".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()))
}

// mean of one channel per pixel over a block of rows across the middle of the frame
fn channel(pixels: &[u8], rows: std::ops::Range<u32>, c: usize) -> f32 {
    let (mut sum, mut count) = (0u32, 0u32);
    for y in rows {
        for x in SIZE.0 / 2 - 16..SIZE.0 / 2 + 16 {
            sum += pixel(pixels, x, y)[c] as u32;
            count += 1;
        }
    }
    sum as f32 / count as f32
}

#[test]
fn global_illumination_bounces_a_lit_wall_onto_the_floor_and_follows_its_record() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the global illumination test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);

    // a brightly lit red wall at z 4 standing on a white floor no light reaches (drawn as its ambient grey), both unlit so only the bounce changes them
    let wall = quad([[-8.0, -1.0, 4.0], [8.0, -1.0, 4.0], [8.0, 4.0, 4.0], [-8.0, 4.0, 4.0]]);
    let floor = quad([[-8.0, -1.0, 0.5], [8.0, -1.0, 0.5], [8.0, -1.0, 4.0], [-8.0, -1.0, 4.0]]);
    let unlit = white_material("shader_module_unlit");
    let identity = Matrix4x4::new(Vector3::zero(), Quaternion::identity(), Vector3::one());
    let frame = |graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, label: &str| {
        // the habits refill the draw calls every tick; the graphics plugin does not clear them
        ledgers[0].write::<SysRecordRendering>(|x| {
            x.draw_calls.clear();
            for (mesh, tint) in [(&wall, Color::new_01(1.0, 0.0, 0.0, 1.0)), (&floor, Color::new_01(0.1, 0.1, 0.1, 1.0))] {
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(mesh.clone(), unlit.clone(), identity.clone(), tint, false));
            }
        });
        render_and_read(graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"))
    };

    let off = frame(&mut graphics, &mut ledgers, "default, never written");
    ledgers[0].write::<SysRecordGlobalIllumination>(|g| g.enabled = true);
    let on = frame(&mut graphics, &mut ledgers, "global illumination on");
    // the pass timer reads its queries back over the next submits; a few collects see this frame's
    for _ in 0..4 {
        graphics.render_submitted();
        device.poll(Maintain::Wait);
    }
    let profile = graphics.drain_gpu_profile().unwrap();
    ledgers[0].write::<SysRecordGlobalIllumination>(|g| g.settings.samples = 10_000);
    let many = frame(&mut graphics, &mut ledgers, "far too many samples");
    ledgers[0].write::<SysRecordGlobalIllumination>(|g| {
        g.settings.samples = 16;
        g.settings.strength = 0.0;
    });
    let none = frame(&mut graphics, &mut ledgers, "zero strength");
    ledgers[0].write::<SysRecordGlobalIllumination>(|g| {
        g.settings.strength = 1.0;
        g.enabled = false;
    });
    let off_again = frame(&mut graphics, &mut ledgers, "global illumination off again");

    // the crease (y -1 at z 4) lands about 92 rows down; rows 94..100 are floor within the default 1 unit radius of the wall,
    // rows 112.. are floor at z 2.4 and nearer, out of its reach
    let (near, far) = (94..100, 112..128);
    let (red, green, blue) = (0, 1, 2);
    assert!((channel(&off, near.clone(), red) - channel(&off, near.clone(), green)).abs() < 1.0, "the plain floor should be grey");
    let gain = channel(&on, near.clone(), red) - channel(&off, near.clone(), red);
    assert!(gain > 8.0, "the red wall did not tint the floor beside it: red rose by {gain}");
    for c in [green, blue] {
        let other = channel(&on, near.clone(), c) - channel(&off, near.clone(), c);
        assert!(other.abs() < 2.0, "the bounce from a red wall changed channel {c} by {other}");
        assert!((channel(&on, far.clone(), c) - channel(&off, far.clone(), c)).abs() < 1.0, "floor beyond the radius changed in channel {c}");
    }
    assert!((channel(&on, far.clone(), red) - channel(&off, far.clone(), red)).abs() < 1.0, "floor beyond the radius was tinted");
    // samples are clamped, so a huge count costs and looks like the most the pass allows, not a hang
    assert!(channel(&many, near.clone(), red) - channel(&off, near, red) > 8.0, "a clamped sample count lost the bounce");
    assert!(none == off, "zero strength still changed the frame");
    assert!(off_again == off, "turning global illumination off did not restore the plain frame");

    if device.features().contains(Features::TIMESTAMP_QUERY) {
        let names: Vec<&str> = profile.samples.iter().map(|x| x.name.as_str()).collect();
        assert!(names.contains(&"post global illumination"), "the pass is not timed: {:?}", names);
    } else {
        println!("no timestamp queries: the pass timer check is skipped");
    }
}
