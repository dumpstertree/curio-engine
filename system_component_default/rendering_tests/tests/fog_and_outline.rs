//! Fog and outline on a real device (lavapipe is enough): each follows its record from frame to frame, and with every effect off the plain 3D frame still reaches the output.
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordFog, SysRecordOutline, SysRecordRendering,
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
                label: Some("fog and outline test"),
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
    let mut material = Material::new("fog and outline test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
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

// turned about the view axis so its edges cross the pixel grid on a slant
fn slanted() -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(0.0, 0.0, 4.0), Quaternion::from_angle_axis(Vector3::new(0.0, 0.0, 1.0), 20.0), Vector3::new(2.0, 2.0, 1.0))
}

// a floor one unit below the camera that runs from behind it out to 400 units ahead
fn floor() -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(0.0, -1.0, 200.0), Quaternion::from_angle_axis(Vector3::new(1.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2), Vector3::new(400.0, 400.0, 1.0))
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("fog and outline test") });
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

#[test]
fn fog_and_outline_follow_their_records_from_frame_to_frame() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the fog and outline test is skipped");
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
    let mut frame_of = |ledgers: &mut Vec<Ledger>, transform: Matrix4x4, label: &str| {
        // the habits refill the draw calls every tick; the graphics plugin does not clear them
        ledgers[0].write::<SysRecordRendering>(|x| {
            x.draw_calls.clear();
            x.draw_calls
                .push(DrawCall::draw_mesh_single(mesh.clone(), unlit.clone(), transform, Color::white(), false));
        });
        render_and_read(&mut graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"))
    };
    let mut frame = |ledgers: &mut Vec<Ledger>, label: &str| frame_of(ledgers, slanted(), label);
    let (width, height) = SIZE;
    let middle = |pixels: &[u8]| pixel(pixels, width / 2, height / 2);
    let corner = |pixels: &[u8]| pixel(pixels, 2, 2);

    // every effect off: the copy pass still puts the white quad on the output
    let plain = frame(&mut ledgers, "plain");
    assert_eq!(middle(&plain), [255, 255, 255, 255], "with every effect off the quad did not reach the output");
    assert_ne!(corner(&plain), middle(&plain), "the background is the quad's colour, so the frame says nothing");

    // fog that is full before the quad (about 4 units away) paints it in the fog colour
    ledgers[0].write::<SysRecordFog>(|f| {
        f.enabled = true;
        f.settings.color = Color::red();
        f.settings.start = 0.0;
        f.settings.end = 1.0;
    });
    let red_fog = frame(&mut ledgers, "red fog");
    assert_eq!(middle(&red_fog), [255, 0, 0, 255], "the quad is not in the fog colour");
    assert_eq!(corner(&red_fog), corner(&plain), "fog reached the empty background");

    // an edit to the colour shows on the next frame
    ledgers[0].write::<SysRecordFog>(|f| f.settings.color = Color::blue());
    let blue_fog = frame(&mut ledgers, "blue fog");
    assert_eq!(middle(&blue_fog), [0, 0, 255, 255], "the fog did not follow its new colour");

    // fog that starts past the quad leaves it alone
    ledgers[0].write::<SysRecordFog>(|f| {
        f.settings.start = 50.0;
        f.settings.end = 100.0;
    });
    assert!(frame(&mut ledgers, "far fog") == plain, "fog that starts behind the quad changed the frame");

    ledgers[0].write::<SysRecordFog>(|f| f.enabled = false);
    assert!(frame(&mut ledgers, "fog off") == plain, "turning fog off did not restore the plain frame");

    // outline: a full darkness blackens the quad's rim but not its flat middle
    ledgers[0].write::<SysRecordOutline>(|o| {
        o.enabled = true;
        o.settings.darkness = 1.0;
    });
    let outlined = frame(&mut ledgers, "outline");
    assert_ne!(outlined, plain, "the outline drew nothing");
    assert_eq!(middle(&outlined), middle(&plain), "the outline darkened the flat middle of the quad");
    let black = |pixels: &[u8]| {
        pixels
            .chunks(4)
            .filter(|p| p[0] == 0 && p[1] == 0 && p[2] == 0)
            .count()
    };
    assert!(black(&outlined) > black(&plain), "no edge pixel went black: {} vs {}", black(&outlined), black(&plain));

    // a darkness of 0 keeps the colour under the edges, so the frame is the plain one
    ledgers[0].write::<SysRecordOutline>(|o| o.settings.darkness = 0.0);
    assert!(frame(&mut ledgers, "outline without darkness") == plain, "an outline with no darkness changed the frame");

    ledgers[0].write::<SysRecordOutline>(|o| o.enabled = false);
    assert!(frame(&mut ledgers, "outline off") == plain, "turning the outline off did not restore the plain frame");

    // a flat floor seen at a slant is no edge however far it runs: only its far rim against the sky may darken
    ledgers[0].write::<SysRecordOutline>(|o| {
        o.enabled = true;
        o.settings.darkness = 1.0;
    });
    let floor_outlined = frame_of(&mut ledgers, floor(), "outlined floor");
    let below_horizon = (height / 2 + 4..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let dark: Vec<(u32, u32)> = below_horizon
        .filter(|(x, y)| pixel(&floor_outlined, *x, *y) != [255, 255, 255, 255])
        .collect();
    assert!(dark.is_empty(), "the outline darkened {} pixels of the open floor, the first at {:?}", dark.len(), dark.first());
}
