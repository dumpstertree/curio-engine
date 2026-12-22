//! Colour depth reduction on a real device (lavapipe is enough): SysRecordColorDepth rounds every channel to its levels, its 4x4 Bayer
//! dither turns a gradient into a fixed ordered pattern whose cells follow render pixels, it shows in the gpu profile, and off restores the frame.
use curio_core::{AssetCache, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, NetworkModes, PluginCommon, Seat, Services, Severity, Vector2};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{ColorDepthSettings, RenderSizeSettings, SysRecordColorDepth, SysRecordRenderSize, SysRecordVignette, UpscaleFilter, VignetteSettings};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use skybox::{SkyboxTypes, SysRecordSkybox};

// a multiple of 4 each way, so a quarter-size frame scales up in whole blocks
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
                label: Some("color depth test"),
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("color depth test") });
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

const BAYER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

// the byte each of `levels` steps is shown as
fn level_bytes(levels: u32) -> Vec<u8> {
    (0..levels)
        .map(|k| (k as f32 * 255.0 / (levels - 1) as f32).round() as u8)
        .collect()
}

// what the pass should show for a flat input byte at render pixel (x, y): the threshold of its dither cell, then rounding to a level
fn expected(byte: u8, levels: u32, strength: f32, scale: u32, x: u32, y: u32) -> u8 {
    let steps = (levels - 1) as f32;
    let threshold = (BAYER[((y / scale) % 4) as usize][((x / scale) % 4) as usize] as f32 + 0.5) / 16.0 - 0.5;
    let level = (byte as f32 / 255.0 * steps + 0.5 + strength * threshold)
        .floor()
        .clamp(0.0, steps);
    level_bytes(levels)[level as usize]
}

fn set_depth(ledgers: &mut [Ledger], enabled: bool, levels: u32, dither_strength: f32, dither_scale: u32) {
    ledgers[0].write::<SysRecordColorDepth>(|c| {
        c.enabled = enabled;
        c.settings = ColorDepthSettings { levels, dither_strength, dither_scale };
    });
}

// mean of each aligned 4x4 block's red channel, which a good dither keeps close to the smooth frame's
fn block_means(pixels: &[u8]) -> Vec<f32> {
    let (width, height) = SIZE;
    let mut means = Vec::new();
    for by in (0..height).step_by(4) {
        for bx in (0..width).step_by(4) {
            let sum: u32 = (0..16)
                .map(|i| pixel(pixels, bx + i % 4, by + i / 4)[0] as u32)
                .sum();
            means.push(sum as f32 / 16.0);
        }
    }
    means
}

fn mean_difference(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f32>() / a.len() as f32
}

#[test]
fn color_depth_follows_its_record_from_frame_to_frame() {
    let Some((device, queue, timed)) = device() else {
        println!("no gpu adapter: the colour depth test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);
    let frame = |graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, label: &str| render_and_read(graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"));
    let (width, height) = SIZE;

    // a white sky under a full vignette fading to black at the corners: a smooth gradient over the whole frame
    ledgers[0].write::<SysRecordSkybox>(|x| x.skybox = SkyboxTypes::Color(Color::white()));
    ledgers[0].write::<SysRecordVignette>(|v| {
        v.enabled = true;
        v.settings = VignetteSettings {
            strength: 1.0,
            radius: 0.0,
            softness: 1.0,
            color: Color::black(),
            roundness: 0.0,
        };
    });
    assert!(!ledgers[0].read::<SysRecordColorDepth>().enabled, "colour depth is on by default");
    let smooth = frame(&mut graphics, &mut ledgers, "never enabled");
    let mut shades: Vec<u8> = smooth.chunks(4).map(|p| p[0]).collect();
    shades.sort();
    shades.dedup();
    assert!(shades.len() > 100, "the gradient is not smooth to begin with: {} shades", shades.len());

    // no dither: every channel takes one of exactly `levels` values, and the gradient becomes wide bands
    for levels in [4, 32] {
        set_depth(&mut ledgers, true, levels, 0.0, 1);
        let banded = frame(&mut graphics, &mut ledgers, "banded");
        let allowed = level_bytes(levels);
        let mut seen: Vec<u8> = banded
            .chunks(4)
            .flat_map(|p| {
                assert!(p[..3].iter().all(|c| allowed.contains(c)), "{levels} levels: a pixel {p:?} is not on a level {allowed:?}");
                p[..3].to_vec()
            })
            .collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen, allowed, "{levels} levels: the frame does not use exactly its levels");
    }
    set_depth(&mut ledgers, true, 4, 0.0, 1);
    let banded = frame(&mut graphics, &mut ledgers, "4 level bands");

    // full dither: still only the levels, but the blocks average out to the smooth gradient instead of stepping in bands
    set_depth(&mut ledgers, true, 4, 1.0, 1);
    let dithered = frame(&mut graphics, &mut ledgers, "4 level dither");
    let allowed = level_bytes(4);
    assert!(
        dithered
            .chunks(4)
            .all(|p| p[..3].iter().all(|c| allowed.contains(c))),
        "the dithered frame left the levels"
    );
    let smooth_means = block_means(&smooth);
    let banded_error = mean_difference(&block_means(&banded), &smooth_means);
    let dithered_error = mean_difference(&block_means(&dithered), &smooth_means);
    assert!(dithered_error < banded_error * 0.4, "the dither does not break up the bands: {dithered_error} against {banded_error} for plain bands");
    // the longest run of identical 4x4 blocks across the frame's middle, away from the white centre: a band without the dither, a block or two with it
    let run = |pixels: &[u8]| {
        let blocks: Vec<Vec<u8>> = (0..(width / 2 - 32) / 4)
            .map(|b| {
                (0..16)
                    .map(|i| pixel(pixels, b * 4 + i % 4, height / 2 + i / 4)[0])
                    .collect()
            })
            .collect();
        blocks
            .chunk_by(|a, b| a == b)
            .map(|r| r.len())
            .max()
            .unwrap_or(0)
    };
    let (plain_run, dithered_run) = (run(&banded), run(&dithered));
    assert!(plain_run >= 8 && dithered_run <= 3, "the gradient still has wide bands: {dithered_run} blocks dithered, {plain_run} plain");
    assert!(frame(&mut graphics, &mut ledgers, "dither again") == dithered, "the dither pattern moved between frames");

    // a flat grey shows the pattern itself: each pixel is exactly its Bayer cell's rounding, fixed to the pixel grid
    ledgers[0].write::<SysRecordVignette>(|v| v.enabled = false);
    set_depth(&mut ledgers, false, 4, 1.0, 1);
    ledgers[0].write::<SysRecordSkybox>(|x| x.skybox = SkyboxTypes::Color(Color::new_0255(100, 100, 100, 255)));
    let grey = pixel(&frame(&mut graphics, &mut ledgers, "grey"), 0, 0)[0];
    assert!(grey % 85 != 0, "the grey {grey} sits on a level, so it shows no pattern");
    for scale in [1, 2] {
        set_depth(&mut ledgers, true, 4, 1.0, scale);
        let pattern = frame(&mut graphics, &mut ledgers, "grey pattern");
        for y in 0..height {
            for x in 0..width {
                let want = expected(grey, 4, 1.0, scale, x, y);
                assert_eq!(pixel(&pattern, x, y)[0], want, "scale {scale}: pixel ({x}, {y}) is off the ordered pattern");
            }
        }
    }

    // a quarter-size frame: the cells are render pixels, so every 4x4 output block is one cell of the pattern
    ledgers[0].write::<SysRecordRenderSize>(|r| r.settings = RenderSizeSettings { scale: 0.25, height: 0, filter: UpscaleFilter::Nearest });
    for scale in [1, 2] {
        set_depth(&mut ledgers, true, 4, 1.0, scale);
        let small = frame(&mut graphics, &mut ledgers, "quarter-size pattern");
        for y in 0..height {
            for x in 0..width {
                let want = expected(grey, 4, 1.0, scale, x / 4, y / 4);
                assert_eq!(pixel(&small, x, y)[0], want, "quarter size, scale {scale}: pixel ({x}, {y}) is off the render pixel grid");
            }
        }
    }
    ledgers[0].write::<SysRecordRenderSize>(|r| r.settings = RenderSizeSettings::default());

    if timed {
        // the profile is read back a frame or more after it was drawn
        let mut names = Vec::new();
        for _ in 0..8 {
            frame(&mut graphics, &mut ledgers, "timed colour depth");
            let profile = graphics
                .drain_gpu_profile()
                .expect("the graphics plugin times the gpu");
            if profile.is_measured() {
                names = profile.samples.into_iter().map(|x| x.name).collect();
                break;
            }
        }
        assert!(names.iter().any(|x| x == "post color depth"), "the colour depth pass's gpu time is missing: {names:?}");
    }

    // off again: the gradient comes back exactly as it was before the effect was ever on
    ledgers[0].write::<SysRecordSkybox>(|x| x.skybox = SkyboxTypes::Color(Color::white()));
    ledgers[0].write::<SysRecordVignette>(|v| v.enabled = true);
    set_depth(&mut ledgers, false, 4, 1.0, 1);
    assert!(frame(&mut graphics, &mut ledgers, "off again") == smooth, "turning colour depth off did not restore the frame");
}
