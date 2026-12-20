//! The painterly shader and render scale on a real device (lavapipe is enough).
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.
//! Set PAINTERLY_SHOT_DIR to save each frame as a png there.

use camera::SysRecordCamera;
use curio_core::{
    ASSET_UID_SHADER_PAINTERLY, AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Assets, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3,
};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, PainterlySettings, SysRecordPainterly, SysRecordRenderScale, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
use lighting::SysRecordSun;
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::{Arc, OnceLock};

const SIZE: (u32, u32) = (256, 192);
// the clear colour the 3D pass draws behind everything (0.2 grey), as srgb
const BACKGROUND: [u8; 3] = [124, 124, 124];

struct Gpus {
    device: &'static Device,
    queue: &'static Queue,
}

// one device and one Services for every test in this binary; None when the machine has no adapter
fn gpu() -> Option<&'static Gpus> {
    static GPU: OnceLock<Option<Gpus>> = OnceLock::new();
    GPU.get_or_init(|| {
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
                    label: Some("painterly test"),
                    required_features: Features::empty(),
                    required_limits: Limits::default(),
                    memory_hints: Default::default(),
                },
                None,
            )
            .block_on()
            .ok()?;
        let (device, queue): (&'static Device, &'static Queue) = (Box::leak(Box::new(device)), Box::leak(Box::new(queue)));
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
        Some(Gpus { device, queue })
    })
    .as_ref()
}

fn graphics_and_ledgers() -> (Box<SystemComponentDefaultGraphics>, Vec<Ledger>) {
    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);
    // a sun from over the camera's shoulder, without shadows: their fixed box would not move with the camera
    ledgers[0].write::<SysRecordSun>(|s| {
        s.cast_shadows = false;
        s.direction = Vector3::new(0.4, -0.5, 1.0);
        s.color = Color::new_01(0.9, 0.85, 0.8, 1.0);
    });
    (graphics, ledgers)
}

// a palette of four bands, dark red at v = 0 to pale yellow at v = 1
fn palette() -> Arc<TextureAsset> {
    let rows: [[u8; 4]; 4] = [[120, 40, 30, 255], [190, 90, 40, 255], [220, 170, 70, 255], [240, 230, 160, 255]];
    let pixels: Vec<u8> = rows.iter().flat_map(|r| r.iter().copied()).collect();
    Arc::new(TextureAsset::new_from_buffer(Some("palette"), 1, 4, &pixels))
}

fn painterly_material() -> Arc<Material> {
    let mut material = Material::new("painterly test", Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_PAINTERLY), false);
    material.set_texture_with_label(Some(palette()), "palette");
    material.finalize();
    Arc::new(material)
}

fn unlit_material() -> Arc<Material> {
    let json = r#"{"shader_module_path":"shader_module_unlit","textures":[{"label":"diffuse"}],"colors":[{"label":"tint"}]}"#;
    let mut material = Material::new("unlit", Arc::new(ShaderDesc::from_bits(&json.as_bytes().to_vec())), false);
    material.set_texture_with_label(Some(Arc::new(TextureAsset::new_from_buffer(Some("white"), 1, 1, &[255, 255, 255, 255]))), "diffuse");
    material.finalize();
    Arc::new(material)
}

// a unit-diameter UV sphere: the palette runs pole to pole, and UV2's U runs around it, so strokes follow the latitudes
fn sphere() -> Arc<Mesh> {
    let (segments, stacks) = (32, 16);
    let mut vertices = Vec::new();
    for j in 0..=stacks {
        let v = j as f32 / stacks as f32;
        let phi = v * std::f32::consts::PI;
        for i in 0..=segments {
            let u = i as f32 / segments as f32;
            let theta = u * std::f32::consts::TAU;
            let n = [phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()];
            vertices.push(Vertex::new(n.map(|x| x * 0.5), n, [1.0; 4], [0.5, v], [u * 3.0, v]));
        }
    }
    let mut indices = Vec::new();
    let row = segments + 1;
    for j in 0..stacks {
        for i in 0..segments {
            let a = j * row + i;
            indices.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    Arc::new(Mesh::new("sphere".to_string(), vertices, indices, Matrix4x4::default()))
}

fn quad() -> Arc<Mesh> {
    let corners = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0; 4], [0.5, 0.5], [0.0, 0.0]))
        .collect();
    Arc::new(Mesh::new("quad".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()))
}

fn draw(ledgers: &mut [Ledger], mesh: &Arc<Mesh>, material: &Arc<Material>, matrix: Matrix4x4) {
    ledgers[0].write::<SysRecordRendering>(|x| {
        x.draw_calls.clear();
        x.draw_calls
            .push(DrawCall::draw_mesh_single(mesh.clone(), material.clone(), matrix, Color::white(), false));
    });
}

fn place_camera(ledgers: &mut [Ledger], position: Vector3) {
    ledgers[0].write::<SysRecordCamera>(|c| c.cameras.position = position);
}

// renders one frame and reads it back as rgba8; panics on a validation error
fn render(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, label: &str) -> Vec<u8> {
    let Gpus { device, queue } = gpu().unwrap();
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("painterly test") });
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
        panic!("the {label} frame failed validation: {error}");
    }
    readback.slice(..).map_async(MapMode::Read, |_| {});
    device.poll(Maintain::Wait);
    let pixels = readback.slice(..).get_mapped_range().to_vec();
    if let Ok(dir) = std::env::var("PAINTERLY_SHOT_DIR") {
        image::save_buffer(format!("{dir}/{label}.png"), &pixels, width, height, image::ColorType::Rgba8).unwrap();
    }
    pixels
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * SIZE.0 + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn is_background(p: [u8; 3]) -> bool {
    (0..3).all(|i| p[i].abs_diff(BACKGROUND[i]) <= 2)
}

// hard steps between horizontally neighbouring sphere pixels: stroke edges make them, smooth shading does not
fn steps(pixels: &[u8]) -> usize {
    let mut count = 0;
    for y in 0..SIZE.1 {
        for x in 0..SIZE.0 - 1 {
            let (a, b) = (pixel(pixels, x, y), pixel(pixels, x + 1, y));
            if is_background(a) || is_background(b) {
                continue;
            }
            count += ((0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap() > 8) as usize;
        }
    }
    count
}

fn sphere_at(position: Vector3) -> Matrix4x4 {
    Matrix4x4::new(position, Quaternion::identity(), Vector3::new(2.6, 2.6, 2.6))
}

#[test]
fn a_painterly_sphere_draws_flat_strokes() {
    if gpu().is_none() {
        println!("no gpu adapter: the painterly test is skipped");
        return;
    }
    let (mut graphics, mut ledgers) = graphics_and_ledgers();
    let (mesh, material) = (sphere(), painterly_material());
    draw(&mut ledgers, &mesh, &material, sphere_at(Vector3::new(0.0, 0.0, 4.0)));

    let strokes = render(&mut graphics, &mut ledgers, "painterly_sphere");
    let centre = pixel(&strokes, SIZE.0 / 2, SIZE.1 / 2);
    assert!(!is_background(centre), "the sphere should cover the centre, got {:?}", centre);
    assert!(is_background(pixel(&strokes, 2, 2)), "the corner should stay clear");

    // the same sphere with every stroke effect off is smooth per-pixel shading
    ledgers[0].write::<SysRecordPainterly>(|p| {
        p.settings = PainterlySettings {
            facet_amount: 0.0,
            color_smear: 0.0,
            color_shift: 0.0,
            per_stroke_light: 0.0,
            ..PainterlySettings::default()
        }
    });
    draw(&mut ledgers, &mesh, &material, sphere_at(Vector3::new(0.0, 0.0, 4.0)));
    let smooth = render(&mut graphics, &mut ledgers, "painterly_sphere_smooth");
    let (stroke_steps, smooth_steps) = (steps(&strokes), steps(&smooth));
    assert!(stroke_steps > 100 && stroke_steps > smooth_steps * 5, "strokes should break the shading into patches: {stroke_steps} steps against {smooth_steps} when smooth");
}

#[test]
fn strokes_stay_on_the_object_when_it_moves() {
    if gpu().is_none() {
        println!("no gpu adapter: the painterly test is skipped");
        return;
    }
    let (mut graphics, mut ledgers) = graphics_and_ledgers();
    let (mesh, material) = (sphere(), painterly_material());
    // a non-uniform scale, so the scaled layout is covered too
    let at = |p: Vector3| Matrix4x4::new(p, Quaternion::identity(), Vector3::new(3.0, 2.2, 2.6));

    draw(&mut ledgers, &mesh, &material, at(Vector3::new(0.0, 0.0, 4.0)));
    place_camera(&mut ledgers, Vector3::zero());
    let still = render(&mut graphics, &mut ledgers, "painterly_still");

    // moving the object and the camera together leaves the frame as it was: the strokes are fixed to the object, not the world
    let offset = Vector3::new(0.37, 0.21, 0.13);
    draw(&mut ledgers, &mesh, &material, at(Vector3::new(0.0, 0.0, 4.0) + offset));
    place_camera(&mut ledgers, offset);
    let moved = render(&mut graphics, &mut ledgers, "painterly_moved");

    let pixels = (SIZE.0 * SIZE.1) as usize;
    let differing = (0..pixels)
        .filter(|&i| (0..3).any(|c| still[i * 4 + c].abs_diff(moved[i * 4 + c]) > 3))
        .count();
    let covered = (0..pixels)
        .filter(|&i| !is_background([still[i * 4], still[i * 4 + 1], still[i * 4 + 2]]))
        .count();
    assert!(covered > pixels / 10, "the sphere should fill a good part of the frame, covers {covered}");
    // float rounding can flip a pixel on a stroke edge, but not the strokes themselves
    assert!(differing * 200 < covered, "{differing} of {covered} sphere pixels changed when object and camera moved together");
}

#[test]
fn a_frame_renders_the_same_twice() {
    if gpu().is_none() {
        println!("no gpu adapter: the painterly test is skipped");
        return;
    }
    let (mut graphics, mut ledgers) = graphics_and_ledgers();
    let (mesh, material) = (sphere(), painterly_material());
    // the draw calls are cleared after every frame, so each frame queues its own
    draw(&mut ledgers, &mesh, &material, sphere_at(Vector3::new(0.0, 0.0, 4.0)));
    let first = render(&mut graphics, &mut ledgers, "painterly_first");
    draw(&mut ledgers, &mesh, &material, sphere_at(Vector3::new(0.0, 0.0, 4.0)));
    let second = render(&mut graphics, &mut ledgers, "painterly_second");
    assert!(first == second, "the stroke layout must not change between frames");
}

#[test]
fn render_scale_draws_fewer_pixels_stretched_to_the_full_frame() {
    if gpu().is_none() {
        println!("no gpu adapter: the render scale test is skipped");
        return;
    }
    assert_eq!(SystemComponentDefaultGraphics::scaled_size((256, 192), 0.5), (128, 96));
    assert_eq!(SystemComponentDefaultGraphics::scaled_size((1280, 720), 0.75), (960, 540));
    assert_eq!(SystemComponentDefaultGraphics::scaled_size((1, 1), 0.25), (1, 1));

    let (mut graphics, mut ledgers) = graphics_and_ledgers();
    let (mesh, material) = (quad(), unlit_material());
    let matrix = Matrix4x4::new(Vector3::new(0.0, 0.0, 4.0), Quaternion::identity(), Vector3::new(2.0, 2.0, 1.0));
    draw(&mut ledgers, &mesh, &material, matrix);
    let full = render(&mut graphics, &mut ledgers, "render_scale_full");
    ledgers[0].write::<SysRecordRenderScale>(|r| r.settings.scale = 0.5);
    draw(&mut ledgers, &mesh, &material, matrix);
    let half = render(&mut graphics, &mut ledgers, "render_scale_half");

    let centre = (SIZE.0 / 2, SIZE.1 / 2);
    assert_eq!(pixel(&full, centre.0, centre.1), [255, 255, 255], "the white quad should cover the centre");
    assert_eq!(pixel(&half, centre.0, centre.1), [255, 255, 255], "at half scale the quad is still stretched over the centre");
    assert!(is_background(pixel(&half, 2, 2)), "and the corner is still clear");
}

#[test]
fn transparent_texels_cut_out_of_a_painterly_material() {
    if gpu().is_none() {
        println!("no gpu adapter: the painterly test is skipped");
        return;
    }
    let (mut graphics, mut ledgers) = graphics_and_ledgers();
    // a card whose texture is clear black on its left half (uv0.x < 0.5) and opaque yellow on its right
    let corners = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0; 4], [p[0] + 0.5, 0.5], [p[0] + 0.5, p[1] + 0.5]))
        .collect();
    let card = Arc::new(Mesh::new("card".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()));
    let texture = TextureAsset::new_from_buffer(Some("half clear"), 4, 1, &[0, 0, 0, 0, 0, 0, 0, 0, 240, 230, 160, 255, 240, 230, 160, 255]);
    let mut material = Material::new("cut-out", Assets::load_asset::<ShaderDesc>(&ASSET_UID_SHADER_PAINTERLY), false);
    material.set_texture_with_label(Some(Arc::new(texture)), "palette");
    material.finalize();
    let material = Arc::new(material);

    draw(&mut ledgers, &card, &material, Matrix4x4::new(Vector3::new(0.0, 0.0, 4.0), Quaternion::identity(), Vector3::new(3.0, 3.0, 1.0)));
    let pixels = render(&mut graphics, &mut ledgers, "painterly_cut_out");
    let (left, right) = (pixel(&pixels, SIZE.0 / 2 - 30, SIZE.1 / 2), pixel(&pixels, SIZE.0 / 2 + 30, SIZE.1 / 2));
    // which half lands on the left of the screen depends on the camera's handedness, so only one of them must be clear
    assert!(is_background(left) != is_background(right), "one half of the card should be cut out: left {left:?}, right {right:?}");
    let painted = if is_background(left) { right } else { left };
    assert!(painted[0] > 40, "the opaque half should take its yellow, not the clear texels' black: {painted:?}");
}
