//! The vignette on a real device (lavapipe is enough): SysRecordVignette leaves the middle of the frame alone, darkens the corners
//! by its strength, follows its roundness and colour, shows in the gpu profile, and turning it off restores the frame.

use curio_core::{AssetCache, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, NetworkModes, PluginCommon, Seat, Services, Severity, Vector2};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{SysRecordVignette, VignetteSettings};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use skybox::{SkyboxTypes, SysRecordSkybox};

// twice as wide as tall, so a round vignette and one following the frame differ along the edges
const SIZE: (u32, u32) = (256, 128);

// None when the machine has no adapter at all
fn device() -> Option<(&'static Device, &'static Queue, bool)> {
    let instance = Instance::new(&InstanceDescriptor { backends: Backends::all(), ..Default::default() });
    let adapter = instance
        .request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .block_on()?;
    let timed = adapter.features().contains(Features::TIMESTAMP_QUERY);
    let (device, queue) = adapter
        .request_device(
            &DeviceDescriptor {
                label: Some("vignette test"),
                required_features: if timed { Features::TIMESTAMP_QUERY } else { Features::empty() },
                required_limits: Limits::default(),
                memory_hints: Default::default(),
            },
            None,
        )
        .block_on()
        .ok()?;
    Some((Box::leak(Box::new(device)), Box::leak(Box::new(queue)), timed))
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("vignette test") });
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
    graphics.render_submitted();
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

// one channel of an sRGB-encoded byte back to linear light, where the vignette mixes
fn linear(byte: u8) -> f32 {
    let c = byte as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

#[test]
fn vignette_follows_its_record_from_frame_to_frame() {
    let Some((device, queue, timed)) = device() else {
        println!("no gpu adapter: the vignette test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);
    // an empty white frame, so every pixel starts the same and full brightness
    ledgers[0].write::<SysRecordSkybox>(|x| x.skybox = SkyboxTypes::Color(Color::white()));
    let frame = |graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, label: &str| render_and_read(graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"));

    let (width, height) = SIZE;
    let middle = (width / 2, height / 2);
    let corners = [(0, 0), (width - 1, 0), (0, height - 1), (width - 1, height - 1)];

    let off = frame(&mut graphics, &mut ledgers, "vignette off");
    let white = pixel(&off, middle.0, middle.1);
    assert!(white[0] > 250 && white[1] > 250 && white[2] > 250, "the sky is not white: {white:?}");
    assert!(corners.iter().all(|&(x, y)| pixel(&off, x, y) == white), "the frame is not flat with the vignette off");

    let strength = 0.5;
    ledgers[0].write::<SysRecordVignette>(|v| {
        v.enabled = true;
        v.settings = VignetteSettings {
            strength,
            radius: 0.5,
            softness: 0.5,
            color: Color::black(),
            roundness: 1.0,
        };
    });
    let on = frame(&mut graphics, &mut ledgers, "vignette on");
    assert_eq!(pixel(&on, middle.0, middle.1), white, "the middle of the frame changed");
    // a quarter of the way to a corner is inside the radius
    assert_eq!(pixel(&on, width * 3 / 8, height * 3 / 8), white, "the frame inside the radius changed");
    for &(x, y) in &corners {
        let p = pixel(&on, x, y);
        for c in 0..3 {
            let got = linear(p[c]) / linear(white[c]);
            assert!((got - (1.0 - strength)).abs() < 0.02, "corner ({x}, {y}) is at {got} of the light, not {}: {p:?}", 1.0 - strength);
        }
    }
    // darker every step out along the diagonal past the radius
    let diagonal: Vec<u8> = (0..middle.1)
        .map(|i| pixel(&on, middle.0 - 2 * i, middle.1 - i)[0])
        .collect();
    assert!(diagonal.windows(2).all(|w| w[1] <= w[0]), "the vignette does not darken steadily outward: {diagonal:?}");
    assert!(diagonal.last() < diagonal.first());

    // round: the top edge's middle is nearer the centre in pixels than the side's, so only the side darkens; following the frame, both do
    let top = (middle.0, 0);
    let side = (0, middle.1);
    assert_eq!(pixel(&on, top.0, top.1), white, "a round vignette darkened the top edge's middle");
    assert!(pixel(&on, side.0, side.1)[0] < white[0], "a round vignette left the side edge's middle alone");
    ledgers[0].write::<SysRecordVignette>(|v| v.settings.roundness = 0.0);
    let framed = frame(&mut graphics, &mut ledgers, "vignette following the frame");
    assert!(pixel(&framed, top.0, top.1)[0] < white[0], "a vignette following the frame left the top edge's middle alone");
    assert_eq!(pixel(&framed, top.0, top.1), pixel(&framed, side.0, side.1), "a vignette following the frame darkens the edges' middles differently");

    // a colour tints the edges instead of darkening them
    ledgers[0].write::<SysRecordVignette>(|v| v.settings.color = Color::red());
    let red = frame(&mut graphics, &mut ledgers, "red vignette");
    let corner = pixel(&red, 0, 0);
    assert!(corner[0] > 250 && corner[1] < 230 && corner[2] < 230, "the corner is not tinted red: {corner:?}");
    assert_eq!(pixel(&red, middle.0, middle.1), white, "the tint reached the middle");

    if timed {
        // the profile is read back a frame or more after it was drawn
        let mut names = Vec::new();
        for _ in 0..8 {
            frame(&mut graphics, &mut ledgers, "timed vignette");
            let profile = graphics
                .drain_gpu_profile()
                .expect("the graphics plugin times the gpu");
            if profile.is_measured() {
                names = profile.samples.into_iter().map(|x| x.name).collect();
                break;
            }
        }
        assert!(names.iter().any(|x| x == "post vignette"), "the vignette's gpu time is missing: {names:?}");
    }

    ledgers[0].write::<SysRecordVignette>(|v| v.enabled = false);
    let off_again = frame(&mut graphics, &mut ledgers, "vignette off again");
    assert!(off_again == off, "turning the vignette off did not restore the frame");
}
