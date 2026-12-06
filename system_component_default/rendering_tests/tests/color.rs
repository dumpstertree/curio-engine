//! Tone mapping and colour grading on a real device (lavapipe is enough): their records switch and retune the pass between frames.
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    ColorGradingSettings, DrawCall, Material, Mesh, SysRecordColorGrading, SysRecordRendering, SysRecordToneMapping, ToneMappingSettings,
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
                label: Some("color test"),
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
    let mut material = Material::new("color test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("color test") });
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

// largest per channel difference between two pixels
fn diff(a: [u8; 4], b: [u8; 4]) -> u8 {
    (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap()
}

#[test]
fn tone_mapping_and_color_grading_follow_their_records() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the color test is skipped");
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
    let mut frame = |ledgers: &mut Vec<Ledger>, label: &str| {
        // the habits refill the draw calls every tick; the graphics plugin does not clear them
        ledgers[0].write::<SysRecordRendering>(|x| {
            x.draw_calls.clear();
            x.draw_calls
                .push(DrawCall::draw_mesh_single(mesh.clone(), unlit.clone(), at(0.0), Color::red(), false));
        });
        render_and_read(&mut graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"))
    };
    let (centre, corner) = ((SIZE.0 / 2, SIZE.1 / 2), (2, 2));
    let at_centre = |pixels: &[u8]| pixel(pixels, centre.0, centre.1);
    let at_corner = |pixels: &[u8]| pixel(pixels, corner.0, corner.1);

    let off = frame(&mut ledgers, "plain");
    assert!(at_centre(&off)[0] > 200 && at_centre(&off)[1] < 40, "the red quad is not at the centre: {:?}", at_centre(&off));

    ledgers[0].write::<SysRecordToneMapping>(|t| t.enabled = true);
    let aces = frame(&mut ledgers, "aces");
    // the filmic curve maps white to about 0.8, so full red comes out darker
    assert!(at_centre(&aces)[0] + 10 < at_centre(&off)[0], "aces did not compress the red quad: {:?} vs {:?}", at_centre(&aces), at_centre(&off));

    ledgers[0].write::<SysRecordToneMapping>(|t| t.settings.exposure = 3.0);
    let exposed = frame(&mut ledgers, "exposed");
    assert!(at_centre(&exposed)[0] > at_centre(&aces)[0] + 10, "more exposure did not brighten: {:?} vs {:?}", at_centre(&exposed), at_centre(&aces));
    assert!(at_corner(&exposed)[0] > at_corner(&aces)[0], "more exposure did not brighten the background");

    ledgers[0].write::<SysRecordToneMapping>(|t| {
        t.enabled = false;
        t.settings = ToneMappingSettings::default();
    });
    ledgers[0].write::<SysRecordColorGrading>(|g| g.enabled = true);
    let neutral = frame(&mut ledgers, "neutral grade");
    assert!(diff(at_centre(&neutral), at_centre(&off)) <= 1 && diff(at_corner(&neutral), at_corner(&off)) <= 1, "the neutral grade changed the frame");

    ledgers[0].write::<SysRecordColorGrading>(|g| g.settings.saturation = 0.0);
    let grey = frame(&mut ledgers, "greyscale");
    let g = at_centre(&grey);
    assert!(diff([g[0], g[0], g[0], 0], g) <= 1, "zero saturation left colour in the quad: {g:?}");

    ledgers[0].write::<SysRecordColorGrading>(|g| {
        g.settings = ColorGradingSettings::default();
        g.settings.temperature = 1.0;
    });
    let warm = frame(&mut ledgers, "warm");
    let (w, o) = (at_corner(&warm), at_corner(&off));
    assert!(w[0] > o[0] && w[2] < o[2], "a warm white balance did not shift the background towards red: {w:?} vs {o:?}");

    ledgers[0].write::<SysRecordColorGrading>(|g| g.enabled = false);
    let off_again = frame(&mut ledgers, "plain again");
    assert!(off_again == off, "turning both off did not restore the plain frame");
}
