//! UiOverlayPass on a real device (lavapipe is enough). A test binary of its own, because the pass reads the
//! gpu from the process-wide Services and the habit tests in src/ install one with no device.

use curio_core::{AssetCache, AssetDatabase, AssetDatabaseListing, AssetPipeline, Assets, Color, CurioNetwork, CurioNetworkParticipant, Gpu, GraphicsMapping, Ledger, Logger, NetworkModes, Services, Severity, Vector2};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, Extent3d, Features, Instance, InstanceDescriptor, Limits, LoadOp, Maintain, MapMode, Operations, Origin3d, PowerPreference, Queue, RenderPassColorAttachment, RenderPassDescriptor,
    RequestAdapterOptions, StoreOp, TexelCopyBufferInfo, TexelCopyBufferLayout, TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use gameplay::form_guid::FormGuid;
use pollster::FutureExt;
use std::io::Write;
use std::sync::{Mutex, MutexGuard, OnceLock};
use ui_overlay::{SysRecordUi, UiClip, UiDrawCall, UiKind, UiOverlayPass, UiRect, UiSpine, UiVector};

const WIDTH: u32 = 128;
const HEIGHT: u32 = 32;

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
                label: Some("ui pass test"),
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

// the shared Services (assets, logger) is not thread-safe, so the tests here take turns
fn serial() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// one device and one Services for the whole binary, since the tests run on parallel threads
fn gpu() -> Option<(&'static Device, &'static Queue)> {
    static GPU: OnceLock<Option<(&'static Device, &'static Queue)>> = OnceLock::new();
    *GPU.get_or_init(|| {
        let (device, queue) = device()?;
        stand_up_services(device, queue);
        Some((device, queue))
    })
}

fn stand_up_services(device: &'static Device, queue: &'static Queue) {
    let services: *mut Services = Box::into_raw(Box::new(Services {
        logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
        assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
        gpu: Gpu {
            device: device as *const Device as *const (),
            queue: queue as *const Queue as *const (),
            capture_texture: std::ptr::null(),
            capture_width: WIDTH,
            capture_height: HEIGHT,
        },
        fixed_delta_time: 0.0,
    }));
    Services::set(services);
}

fn target(device: &Device) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("ui pass target"),
        size: Extent3d { width: WIDTH, height: HEIGHT, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn screen(draw_calls: Vec<UiDrawCall>) -> Vec<Ledger> {
    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledger = Ledger::new(network);
    ledger.write::<SysRecordUi>(|screen| {
        screen.viewport = Vector2::new(WIDTH as f32, HEIGHT as f32);
        screen.draw_calls = draw_calls;
    });
    vec![ledger]
}

// a 2x2 png registered under `uid`: `top` on the upper row, `bottom` on the lower
fn register_texture(uid: i16, top: [u8; 4], bottom: [u8; 4]) {
    let pixels = image::RgbaImage::from_fn(2, 2, |_, y| image::Rgba(if y == 0 { top } else { bottom }));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(pixels)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageOutputFormat::Png)
        .unwrap();
    Assets::append_listing(format!("ui test texture {}", uid), uid, AssetDatabaseListing::Embedded(png));
}

fn image_call(rect: UiRect, color: Color, uid: i16, order: u32) -> UiDrawCall {
    UiDrawCall::new(rect, color, UiKind::Image, 0.0, String::new(), 12.0, FormGuid::from_u128(order as u128), order).with_image(Some(uid))
}

fn pixel(bytes: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * WIDTH + x) * 4) as usize;
    [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
}

// counts the pixels of one frame that are no longer the grey the corner pixel still has
fn changed_pixels(pass: &mut UiOverlayPass, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, target: &Texture) -> usize {
    let bytes = render(pass, ledgers, device, queue, target);
    let grey = bytes[0..4].to_vec();
    bytes
        .chunks(4)
        .filter(|pixel| *pixel != grey.as_slice())
        .count()
}

// renders one frame of the pass over a mid-grey target and reads it back as rgba8
fn render(pass: &mut UiOverlayPass, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, target: &Texture) -> Vec<u8> {
    let view = target.create_view(&TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("ui pass test") });
    {
        let _clear = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("clear to grey"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(egui_wgpu::wgpu::Color { r: 0.5, g: 0.5, b: 0.5, a: 1.0 }),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
    }
    let mappings = vec![GraphicsMapping::new(Vector2::zero(), Vector2::one())];
    pass.draw_ui_overlays(ledgers, &mut encoder, &view, &mappings);

    // WIDTH * 4 is a multiple of 256, so rows carry no padding
    let readback = device.create_buffer(&BufferDescriptor {
        label: Some("ui pass readback"),
        size: (WIDTH * HEIGHT * 4) as u64,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        TexelCopyTextureInfo {
            texture: target,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        TexelCopyBufferInfo {
            buffer: &readback,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 4),
                rows_per_image: Some(HEIGHT),
            },
        },
        Extent3d { width: WIDTH, height: HEIGHT, depth_or_array_layers: 1 },
    );
    queue.submit(std::iter::once(encoder.finish()));
    readback.slice(..).map_async(MapMode::Read, |_| {});
    device.poll(Maintain::Wait);
    let bytes = readback.slice(..).get_mapped_range().to_vec();
    readback.unmap();
    bytes
}

#[test]
fn a_screen_of_only_text_labels_paints_on_its_first_frame() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    let target = target(device);
    let mut ledgers = screen(vec![UiDrawCall::new(UiRect::new(4.0, 4.0, 120.0, 24.0), Color::white(), UiKind::Text, 0.0, "HELLO".to_string(), 16.0, FormGuid::from_u128(1), 0)]);
    let mut pass = UiOverlayPass::new();

    // the corner pixel is the grey the glyphs are compared against, so it must stay clear of them
    let first = changed_pixels(&mut pass, &mut ledgers, device, queue, &target);
    assert!(first > 0, "a text-only screen painted nothing on its first frame");
    let second = changed_pixels(&mut pass, &mut ledgers, device, queue, &target);
    assert_eq!(first, second, "the label changed between the first and second frame");
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

#[test]
fn an_image_leaf_paints_its_texture_stretched_and_tinted() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    register_texture(9101, RED, BLUE);
    let target = target(device);
    let mut pass = UiOverlayPass::new();

    let full = UiRect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
    let mut ledgers = screen(vec![image_call(full, Color::white(), 9101, 0)]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert_eq!(pixel(&bytes, 64, 2), RED, "top of the box is not the texture's top row");
    assert_eq!(pixel(&bytes, 64, 29), BLUE, "bottom of the box is not the texture's bottom row");

    // a yellow tint keeps red and drops blue
    let mut ledgers = screen(vec![image_call(full, "#ffff00ff".parse().unwrap_or(Color::white()), 9101, 0)]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert_eq!(pixel(&bytes, 64, 2), RED);
    assert_eq!(pixel(&bytes, 64, 29), [0, 0, 0, 255]);
}

#[test]
fn a_missing_texture_paints_the_flat_quad_and_logs_once() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    let mut ledgers = screen(vec![image_call(UiRect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32), Color::white(), 9199, 0)]);
    let first = render(&mut pass, &mut ledgers, device, queue, &target);
    let second = render(&mut pass, &mut ledgers, device, queue, &target);
    assert_eq!((pixel(&first, 64, 16), pixel(&second, 64, 16)), (WHITE, WHITE));
    let warnings = Services::get()
        .logger()
        .drain()
        .into_iter()
        .filter(|(_, line)| line.contains("image texture 9199"))
        .count();
    assert_eq!(warnings, 1, "the missing texture should be logged exactly once");
}

#[test]
fn images_and_boxes_keep_their_paint_order() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    register_texture(9102, RED, RED);
    register_texture(9103, BLUE, BLUE);
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    // red image, blue image over its middle, red image over that, then a white box: four switches of texture
    let mut ledgers = screen(vec![
        image_call(UiRect::new(0.0, 0.0, 128.0, 32.0), Color::white(), 9102, 0),
        image_call(UiRect::new(32.0, 0.0, 64.0, 32.0), Color::white(), 9103, 1),
        image_call(UiRect::new(56.0, 8.0, 16.0, 16.0), Color::white(), 9102, 2),
        UiDrawCall::new(UiRect::new(100.0, 0.0, 28.0, 32.0), Color::white(), UiKind::Block, 0.0, String::new(), 12.0, FormGuid::from_u128(3), 3),
    ]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert_eq!(pixel(&bytes, 8, 16), RED);
    assert_eq!(pixel(&bytes, 40, 16), BLUE, "the second image should cover the first");
    assert_eq!(pixel(&bytes, 64, 16), RED, "the third image should cover the second");
    assert_eq!(pixel(&bytes, 110, 16), WHITE, "the box should cover the images");
}

// a spine-c 3.8 export zipped like a project asset: one 20x10 px box on the root bone, its atlas page all `color`
fn register_spine(uid: i16, color: [u8; 4]) {
    let json = r#"{
        "skeleton": { "hash": "fixture", "spine": "3.8.99", "width": 20, "height": 10 },
        "bones": [ { "name": "root" } ],
        "slots": [ { "name": "box", "bone": "root", "attachment": "box" } ],
        "skins": [ { "name": "default", "attachments": { "box": { "box": { "width": 20, "height": 10 } } } } ],
        "animations": { "idle": { "bones": { "root": { "translate": [ { "time": 0, "x": 0, "y": 0 } ] } } } }
    }"#;
    let atlas = "box.png\nsize: 32,32\nformat: RGBA8888\nfilter: Linear,Linear\nrepeat: none\nbox\n  rotate: false\n  xy: 0, 0\n  size: 20, 10\n  orig: 20, 10\n  offset: 0, 0\n  index: -1\n";
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(32, 32, image::Rgba(color)))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageOutputFormat::Png)
        .unwrap();
    let mut zipped = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut zipped);
        let options = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in [("box.json", json.as_bytes()), ("box.atlas", atlas.as_bytes()), ("box.png", png.as_slice())] {
            writer.start_file(name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    Assets::append_listing(format!("ui test spine {}", uid), uid, AssetDatabaseListing::Embedded(zipped.into_inner()));
}

fn spine_call(rect: UiRect, uid: i16, animation: &str) -> UiDrawCall {
    UiDrawCall::new(rect, Color::white(), UiKind::Spine, 0.0, String::new(), 12.0, FormGuid::from_u128(1), 0).with_spine(Some(UiSpine::new(uid, animation, 0.0, true)))
}

#[test]
fn a_spine_leaf_paints_its_skeleton_fitted_in_the_box() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    register_spine(9301, RED);
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    // the 2:1 box fits 48x24 in the middle of the 120x24 rect, x 40..88; an empty name plays the first animation
    let mut ledgers = screen(vec![spine_call(UiRect::new(4.0, 4.0, 120.0, 24.0), 9301, "")]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert_eq!(pixel(&bytes, 64, 16), RED);
    assert_eq!(pixel(&bytes, 44, 8), RED);
    let grey = pixel(&bytes, 0, 0);
    assert_eq!(pixel(&bytes, 20, 16), grey, "the box is fitted, not stretched over the rect");
    assert_eq!(pixel(&bytes, 100, 16), grey, "the box is fitted, not stretched over the rect");
}

#[test]
fn a_spine_leaf_that_cannot_play_paints_nothing_and_logs_once() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    register_spine(9302, RED);
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    Services::get().logger().drain();
    let rect = UiRect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
    let mut ledgers = screen(vec![spine_call(rect, 9302, "no such animation"), spine_call(rect, 9399, "")]);
    assert_eq!(changed_pixels(&mut pass, &mut ledgers, device, queue, &target), 0);
    assert_eq!(changed_pixels(&mut pass, &mut ledgers, device, queue, &target), 0);
    let lines: Vec<String> = Services::get()
        .logger()
        .drain()
        .into_iter()
        .map(|(_, line)| line)
        .collect();
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.contains("no animation 'no such animation'"))
            .count(),
        1,
        "{:?}",
        lines
    );
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.contains("spine asset 9399"))
            .count(),
        1,
        "{:?}",
        lines
    );
}

#[test]
fn a_vector_leaf_fills_its_path_stretched_over_the_box_with_holes_and_soft_edges() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    // a square ring in a 32x32 view, drawn twice as wide: outer x 4..60 y 2..30, hole x 20..44 y 10..22
    let ring = UiVector::new("M2 2 H30 V30 H2 Z M10 10 H22 V22 H10 Z", true, Vector2::new(32.0, 32.0));
    let call = UiDrawCall::new(UiRect::new(0.0, 0.0, 64.0, 32.0), Color::white(), UiKind::Vector, 0.0, String::new(), 12.0, FormGuid::from_u128(1), 0).with_vector(Some(ring));
    let mut ledgers = screen(vec![call]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    let grey = pixel(&bytes, 127, 0);
    assert_eq!(pixel(&bytes, 8, 16), WHITE, "the ring itself should be filled");
    assert_eq!(pixel(&bytes, 56, 6), WHITE, "the ring should stretch to the box's width");
    assert_eq!(pixel(&bytes, 32, 16), grey, "the even-odd hole should stay clear");
    assert_eq!(pixel(&bytes, 100, 16), grey, "nothing should paint outside the path");
    let edge = pixel(&bytes, 3, 16);
    assert!(edge != WHITE && edge != grey && edge[0] > grey[0], "the outline should fade over one pixel, got {:?}", edge);

    // the same ring filled nonzero: both squares wind the same way, so the hole fills
    let solid = UiVector::new("M2 2 H30 V30 H2 Z M10 10 H22 V22 H10 Z", false, Vector2::new(32.0, 32.0));
    let call = UiDrawCall::new(UiRect::new(0.0, 0.0, 64.0, 32.0), Color::white(), UiKind::Vector, 0.0, String::new(), 12.0, FormGuid::from_u128(1), 0).with_vector(Some(solid));
    let mut ledgers = screen(vec![call]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert_eq!(pixel(&bytes, 32, 16), WHITE);
}

#[test]
fn a_vector_leaf_without_a_path_paints_nothing() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    let empty = UiDrawCall::new(UiRect::new(0.0, 0.0, 64.0, 32.0), Color::white(), UiKind::Vector, 0.0, String::new(), 12.0, FormGuid::from_u128(1), 0);
    let mut ledgers = screen(vec![empty]);
    assert_eq!(changed_pixels(&mut pass, &mut ledgers, device, queue, &target), 0);
}

fn block_call(rect: UiRect, clip: Option<UiClip>) -> UiDrawCall {
    UiDrawCall::new(rect, Color::white(), UiKind::Block, 0.0, String::new(), 12.0, FormGuid::from_u128(0), 0).with_clip(clip)
}

#[test]
fn a_clipped_box_paints_only_inside_its_clip() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    let full = UiRect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
    let middle = UiClip::of_box(UiRect::new(32.0, 0.0, 64.0, 32.0), 0.0, Vector2::one());
    let mut ledgers = screen(vec![block_call(full, Some(middle))]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    let grey = pixel(&bytes, 0, 0);
    assert_ne!(grey, WHITE);
    assert_eq!((pixel(&bytes, 16, 16), pixel(&bytes, 64, 16), pixel(&bytes, 110, 16)), (grey, WHITE, grey));

    // a clip with no area hides the box altogether
    let nothing = UiClip::of_box(UiRect::new(32.0, 0.0, 0.0, 32.0), 0.0, Vector2::one());
    let mut ledgers = screen(vec![block_call(full, Some(nothing))]);
    assert_eq!(changed_pixels(&mut pass, &mut ledgers, device, queue, &target), 0);
}

#[test]
fn a_turned_clip_cuts_along_its_turned_edges() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    // a 32 px square at x 48..80 turned an eighth: a diamond reaching 22.6 px from (64, 16)
    let diamond = UiClip::of_box(UiRect::new(48.0, 0.0, 32.0, 32.0), std::f32::consts::FRAC_PI_4, Vector2::one());
    let mut ledgers = screen(vec![block_call(UiRect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32), Some(diamond))]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    let grey = pixel(&bytes, 0, 0);
    assert_eq!(pixel(&bytes, 64, 16), WHITE);
    assert_eq!(pixel(&bytes, 44, 16), WHITE, "the diamond's left point reaches past the upright square");
    assert_eq!(pixel(&bytes, 50, 2), grey, "the upright square's corner is cut off");
}

#[test]
fn a_clipped_image_keeps_its_texture_where_it_shows() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    register_texture(9104, RED, BLUE);
    let target = target(device);
    let mut pass = UiOverlayPass::new();
    let bottom = UiClip::of_box(UiRect::new(0.0, 16.0, WIDTH as f32, 16.0), 0.0, Vector2::one());
    let mut ledgers = screen(vec![image_call(UiRect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32), Color::white(), 9104, 0).with_clip(Some(bottom))]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert_eq!(pixel(&bytes, 64, 4), pixel(&bytes, 0, 0), "the cut-away top half paints nothing");
    assert_eq!(pixel(&bytes, 64, 29), BLUE, "the bottom keeps the texture's bottom row, not a stretched copy");
}

// pixels within 2 of `rgb` on every channel
fn pixels_near(bytes: &[u8], rgb: [u8; 3]) -> usize {
    bytes
        .chunks(4)
        .filter(|pixel| (0..3).all(|channel| (pixel[channel] as i32 - rgb[channel] as i32).abs() <= 2))
        .count()
}

fn label(kind: UiKind, color: &str) -> UiDrawCall {
    let color = color.parse().unwrap_or(Color::clear());
    UiDrawCall::new(UiRect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32), color, kind, 0.0, "HHHH".to_string(), 24.0, FormGuid::from_u128(1), 0)
}

#[test]
fn a_text_leaf_paints_its_glyphs_in_its_own_colour() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    let target = target(device);
    let mut pass = UiOverlayPass::new();

    let mut ledgers = screen(vec![label(UiKind::Text, "#ff4762ff")]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert!(pixels_near(&bytes, [0xff, 0x47, 0x62]) > 20, "a red text leaf painted no red glyphs");
    assert_eq!(pixels_near(&bytes, [0, 0, 0]), 0, "a red text leaf still painted black ink");

    let mut ledgers = screen(vec![label(UiKind::Text, "#000000ff")]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert!(pixels_near(&bytes, [0, 0, 0]) > 20, "a black text leaf painted no dark glyphs");
}

#[test]
fn a_button_label_keeps_black_ink_on_its_coloured_box() {
    let _serial = serial();
    let Some((device, queue)) = gpu() else {
        println!("no gpu adapter: the ui pass test is skipped");
        return;
    };
    let target = target(device);
    let mut pass = UiOverlayPass::new();

    let mut ledgers = screen(vec![label(UiKind::Button, "#ff0000ff")]);
    let bytes = render(&mut pass, &mut ledgers, device, queue, &target);
    assert!(pixels_near(&bytes, [255, 0, 0]) > 20, "the button's box is not red");
    assert!(pixels_near(&bytes, [0, 0, 0]) > 20, "the button's label is not black ink");
}
