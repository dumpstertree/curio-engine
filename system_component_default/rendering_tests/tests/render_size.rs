//! SysRecordRenderSize on a real device (lavapipe is enough): a small 3D frame is stretched over the output in even nearest blocks
//! or blended with linear, the ui overlay stays sharp at full size on top, the gpu profile shows it, and full size restores the frame.

use curio_core::{AssetCache, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, NetworkModes, PluginCommon, Seat, Services, Severity, Vector2};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{RenderSizeSettings, SysRecordBloom, SysRecordRenderSize, SysRecordVignette, UpscaleFilter, VignetteSettings};
use gameplay::form_guid::FormGuid;
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use skybox::{SkyboxTypes, SysRecordSkybox};
use ui_overlay::{SysRecordUi, UiDrawCall, UiKind, UiRect};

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
                label: Some("render size test"),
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("render size test") });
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

// the blocks of `side` pixels whose pixels are not all the same, outside the ui box
fn uneven_blocks(pixels: &[u8], side: u32, ui: UiRect) -> usize {
    let (width, height) = SIZE;
    let mut uneven = 0;
    for by in (0..height).step_by(side as usize) {
        for bx in (0..width).step_by(side as usize) {
            let (x, y, end) = (bx as f32, by as f32, side as f32);
            if x < ui.x + ui.width && x + end > ui.x && y < ui.y + ui.height && y + end > ui.y {
                continue;
            }
            let first = pixel(pixels, bx, by);
            if (0..side).any(|y| (0..side).any(|x| pixel(pixels, bx + x, by + y) != first)) {
                uneven += 1;
            }
        }
    }
    uneven
}

fn set_size(ledgers: &mut [Ledger], settings: RenderSizeSettings) {
    ledgers[0].write::<SysRecordRenderSize>(|r| r.settings = settings);
}

// "3d" and every "post ..." pass, summed over several measured frames
fn frame_gpu_micros(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue) -> (f64, Vec<String>) {
    let mut total = 0.0;
    let mut names = Vec::new();
    let mut measured = 0;
    for _ in 0..40 {
        render_and_read(graphics, ledgers, device, queue).expect("a timed frame failed validation");
        let profile = graphics
            .drain_gpu_profile()
            .expect("the graphics plugin times the gpu");
        if !profile.is_measured() {
            continue;
        }
        measured += 1;
        // the first measured frames can still carry the old size's timings
        if measured <= 2 {
            continue;
        }
        total += profile
            .samples
            .iter()
            .filter(|x| x.name == "3d" || x.name.starts_with("post "))
            .map(|x| x.micros)
            .sum::<f64>();
        names = profile.samples.into_iter().map(|x| x.name).collect();
        if measured == 12 {
            break;
        }
    }
    (total, names)
}

#[test]
fn a_small_3d_frame_scales_up_under_a_full_size_ui() {
    let Some((device, queue, timed)) = device() else {
        println!("no gpu adapter: the render size test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);
    // a white sky under a vignette ramping from the middle, so the 3D frame changes from pixel to pixel everywhere
    ledgers[0].write::<SysRecordSkybox>(|x| x.skybox = SkyboxTypes::Color(Color::white()));
    ledgers[0].write::<SysRecordVignette>(|v| {
        v.enabled = true;
        v.settings = VignetteSettings {
            strength: 0.9,
            radius: 0.0,
            softness: 1.0,
            color: Color::black(),
            roundness: 1.0,
        };
    });
    // a red ui box whose edges fall inside the 4-pixel blocks, so a scaled ui would move them
    let ui = UiRect::new(10.0, 6.0, 21.0, 11.0);
    ledgers[0].write::<SysRecordUi>(|screen| {
        screen.viewport = Vector2::new(SIZE.0 as f32, SIZE.1 as f32);
        screen.draw_calls = vec![UiDrawCall::new(ui, Color::red(), UiKind::Panel, 0.0, String::new(), 12.0, FormGuid::from_u128(1), 0)];
    });
    let frame = |graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, label: &str| render_and_read(graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"));
    let red = |p: [u8; 4]| p[0] > 250 && p[1] < 5 && p[2] < 5;
    let ui_is_sharp = |pixels: &[u8], label: &str| {
        let (x0, y0, x1, y1) = (10, 6, 31, 17);
        let row = (y0 + y1) / 2;
        let column = (x0 + x1) / 2;
        for (inside, outside) in [((x0, row), (x0 - 1, row)), ((x1 - 1, row), (x1, row)), ((column, y0), (column, y0 - 1)), ((column, y1 - 1), (column, y1))] {
            assert!(red(pixel(pixels, inside.0, inside.1)), "{label}: the ui box does not reach {inside:?}: {:?}", pixel(pixels, inside.0, inside.1));
            assert!(!red(pixel(pixels, outside.0, outside.1)), "{label}: the ui box spills to {outside:?}");
        }
    };

    let full = frame(&mut graphics, &mut ledgers, "full size");
    ui_is_sharp(&full, "full size");
    assert!(uneven_blocks(&full, 4, ui) > 0, "the full-size frame has no detail to scale");

    // a quarter of 256x128 is 64x32: every frame pixel is a 4x4 block
    set_size(&mut ledgers, RenderSizeSettings { scale: 0.25, ..Default::default() });
    let nearest = frame(&mut graphics, &mut ledgers, "quarter nearest");
    assert_eq!(uneven_blocks(&nearest, 4, ui), 0, "a nearest-scaled frame has blocks that are not one colour");
    assert!(uneven_blocks(&nearest, 8, ui) > 0, "the nearest-scaled frame is made of blocks larger than 4 pixels");
    ui_is_sharp(&nearest, "quarter nearest");
    // the blocks show the same picture, not a shifted or flipped one
    for (x, y) in [(64, 64), (128, 64), (200, 100), (250, 120), (128, 2)] {
        let (a, b) = (pixel(&nearest, x, y), pixel(&full, x, y));
        assert!((0..3).all(|c| a[c].abs_diff(b[c]) <= 24), "the scaled frame at ({x}, {y}) is {a:?}, the full one {b:?}");
    }

    set_size(
        &mut ledgers,
        RenderSizeSettings {
            scale: 0.25,
            filter: UpscaleFilter::Linear,
            ..Default::default()
        },
    );
    let linear = frame(&mut graphics, &mut ledgers, "quarter linear");
    assert!(uneven_blocks(&linear, 4, ui) > 0, "a linear-scaled frame still shows hard blocks");
    ui_is_sharp(&linear, "quarter linear");

    // a fixed 64 lines on a 128-line output is half size: 2x2 blocks
    set_size(&mut ledgers, RenderSizeSettings { height: 64, ..Default::default() });
    let lines = frame(&mut graphics, &mut ledgers, "64 lines");
    assert_eq!(uneven_blocks(&lines, 2, ui), 0, "a 64-line frame is not in 2x2 blocks");
    assert!(uneven_blocks(&lines, 4, ui) > 0, "a 64-line frame is made of blocks larger than 2 pixels");
    ui_is_sharp(&lines, "64 lines");

    if timed {
        // bloom adds a pyramid of passes whose cost follows the frame size
        ledgers[0].write::<SysRecordBloom>(|b| b.enabled = true);
        set_size(&mut ledgers, RenderSizeSettings::default());
        let (full_micros, full_names) = frame_gpu_micros(&mut graphics, &mut ledgers, device, queue);
        assert!(!full_names.iter().any(|x| x.starts_with("upscale")), "a full-size frame ran the upscale: {full_names:?}");
        set_size(&mut ledgers, RenderSizeSettings { scale: 0.25, ..Default::default() });
        let (small_micros, small_names) = frame_gpu_micros(&mut graphics, &mut ledgers, device, queue);
        assert!(small_names.iter().any(|x| x == "upscale nearest"), "the upscale's gpu time is missing: {small_names:?}");
        println!("3d and post gpu time over 10 frames: full {full_micros:.0}us, quarter {small_micros:.0}us");
        assert!(small_micros < full_micros, "the quarter-size frame took no less gpu time ({small_micros}us) than full size ({full_micros}us)");
        ledgers[0].write::<SysRecordBloom>(|b| b.enabled = false);
    }

    // back to the default, the frame is exactly as before
    set_size(&mut ledgers, RenderSizeSettings::default());
    let again = frame(&mut graphics, &mut ledgers, "full size again");
    assert!(again == full, "returning to full size did not restore the frame");
}
