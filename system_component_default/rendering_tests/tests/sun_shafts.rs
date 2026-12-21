//! Sun shafts on a real device (lavapipe is enough): sunlight through a hole in a roof shows as a shaft with the sun off-screen,
//! a foreground object gets no glow from the air behind it, the glow is smooth, and the pass is off by default and without shadows.
//! A test binary of its own, because the graphics read the gpu and the frame size from the process-wide Services.

use camera::SysRecordCamera;
use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordRendering, SysRecordSunShafts,
    data::{material::ShaderDesc, mesh::Vertex},
};
use lighting::SysRecordSun;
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
                label: Some("sun shafts test"),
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

// a lit material on a white texture, so a pixel's brightness is its lighting
fn white_material(shader_module_path: &str) -> Arc<Material> {
    let json = format!(r#"{{"shader_module_path":"{shader_module_path}","textures":[{{"label":"diffuse"}}],"colors":[{{"label":"tint"}}]}}"#);
    let mut material = Material::new("sun shafts test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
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

// a horizontal rectangle centred at (x, y, z), `sx` wide on x and `sz` deep on z
fn flat(x: f32, y: f32, z: f32, sx: f32, sz: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, y, z), Quaternion::from_angle_axis(Vector3::new(1.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2), Vector3::new(sx, sz, 1.0))
}

fn upright(x: f32, y: f32, z: f32, size: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, y, z), Quaternion::identity(), Vector3::new(size, size, 1.0))
}

// a roof at height 3 over everything but a 2 by 2 hole straight ahead at z 8, and a dark wall at z 20 to end the view
fn roof_with_a_hole() -> Vec<(Matrix4x4, Color, bool)> {
    let roof = Color::white();
    vec![
        (flat(-25.5, 3.0, 0.0, 49.0, 100.0), roof, true),
        (flat(25.5, 3.0, 0.0, 49.0, 100.0), roof, true),
        (flat(0.0, 3.0, -21.5, 2.0, 57.0), roof, true),
        (flat(0.0, 3.0, 29.5, 2.0, 41.0), roof, true),
        (upright(0.0, 0.0, 20.0, 200.0), Color::new_01(0.1, 0.1, 0.1, 1.0), false),
    ]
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("sun shafts test") });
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

fn luma(pixels: &[u8], x: u32, y: u32) -> f32 {
    let i = ((y * SIZE.0 + x) * 4) as usize;
    0.2126 * pixels[i] as f32 + 0.7152 * pixels[i + 1] as f32 + 0.0722 * pixels[i + 2] as f32
}

// how much brighter the shafts made each pixel
fn glow(on: &[u8], off: &[u8]) -> Vec<f32> {
    (0..SIZE.1)
        .flat_map(|y| (0..SIZE.0).map(move |x| (x, y)))
        .map(|(x, y)| luma(on, x, y) - luma(off, x, y))
        .collect()
}

struct Scene {
    graphics: Box<SystemComponentDefaultGraphics>,
    ledgers: Vec<Ledger>,
    device: &'static Device,
    queue: &'static Queue,
    mesh: Arc<Mesh>,
    lit: Arc<Material>,
}

impl Scene {
    fn new(device: &'static Device, queue: &'static Queue, seats: usize) -> Scene {
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers: Vec<Ledger> = (0..seats).map(|_| Ledger::new(network.clone())).collect();
        let mut graphics = SystemComponentDefaultGraphics::new();
        let width = 1.0 / seats as f32;
        let formation = Formation::custom(
            (0..seats)
                .map(|i| Seat::new(GraphicsMapping::new(Vector2::new(i as f32 * width, 0.0), Vector2::new((i + 1) as f32 * width, 1.0)), Vec::new(), NetworkModes::LocalHost))
                .collect(),
        );
        graphics.set_formation(&mut ledgers, &formation);
        let mut scene = Scene {
            graphics,
            ledgers,
            device,
            queue,
            mesh: quad(),
            lit: white_material("shader_module_lit"),
        };
        for ledger in scene.ledgers.iter_mut() {
            ledger.write::<SysRecordCamera>(|c| {
                c.cameras.position = Vector3::zero();
                c.cameras.rotation = Quaternion::identity();
                c.cameras.znear = 0.1;
                c.cameras.zfar = 200.0;
            });
            // high overhead, so the sun is far off the top of the screen
            ledger.write::<SysRecordSun>(|sun| {
                sun.cast_shadows = true;
                sun.direction = Vector3::new(0.0, -1.0, 0.15);
                sun.color = Color::white();
                sun.shadow_distance = 30.0;
            });
        }
        scene
    }
    fn shafts(&mut self, enabled: bool) {
        self.ledgers[0].write::<SysRecordSunShafts>(|s| {
            s.enabled = enabled;
            s.settings.intensity = 2.0;
            s.settings.density = 0.1;
        });
    }
    fn frame(&mut self, draws: &[(Matrix4x4, Color, bool)], label: &str) -> Vec<u8> {
        let (mesh, lit) = (self.mesh.clone(), self.lit.clone());
        for ledger in self.ledgers.iter_mut() {
            ledger.write::<SysRecordRendering>(|r| {
                r.draw_calls.clear();
                for (transform, color, casts) in draws {
                    r.draw_calls
                        .push(DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), *transform, *color, *casts));
                }
            });
        }
        let pixels = render_and_read(&mut self.graphics, &mut self.ledgers, self.device, self.queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"));
        dump(&pixels, label);
        pixels
    }
}

// SUN_SHAFTS_DUMP=<folder> writes each frame there as raw rgba8, to look at the shafts by eye
fn dump(pixels: &[u8], label: &str) {
    if let Ok(folder) = std::env::var("SUN_SHAFTS_DUMP") {
        let name = label.replace(' ', "_");
        std::fs::write(format!("{folder}/{name}_{}x{}.rgba", SIZE.0, SIZE.1), pixels).expect("the dump folder is writable");
    }
}

// one test, so the scenes do not race on the process-wide Services
#[test]
fn sun_shafts() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the sun shafts test is skipped");
        return;
    };
    stand_up_services(device, queue);
    let mut scene = Scene::new(device, queue, 1);
    shaft_through_a_hole(&mut scene);
    foreground_gets_no_glow_from_behind(&mut scene);
    off_by_default_and_without_shadows(&mut scene);
    each_seat_marches_its_own_view(device, queue);
}

// the sun is far above the screen, so a shaft can only come from marching the shadow map, not from where the sun is drawn
fn shaft_through_a_hole(scene: &mut Scene) {
    let (width, height) = SIZE;
    let world = roof_with_a_hole();
    scene.shafts(false);
    let off = scene.frame(&world, "hole off");
    scene.shafts(true);
    let on = scene.frame(&world, "hole on");
    let added = glow(&on, &off);
    let at = |x: u32, y: u32| added[(y * width + x) as usize];

    // across the middle row: the column of lit air under the hole glows, the air under the roof to either side does not
    let mid = height / 2;
    let centre = at(width / 2, mid);
    let side = at(width / 2 - width / 4, mid).max(at(width / 2 + width / 4, mid));
    assert!(centre >= 15.0, "the shaft under the hole does not glow: {centre}");
    assert!(side <= 0.25 * centre, "air under the roof glows as much as the shaft: {side} beside {centre}");
    // a shaft, not a spot: it runs down the frame from the hole
    for y in [mid - height / 8, mid + height / 8] {
        assert!(at(width / 2, y) >= 0.5 * centre, "the shaft does not reach row {y}: {} against {centre}", at(width / 2, y));
    }
    // nothing is lit by it twice: the glow is never negative
    assert!(added.iter().all(|g| *g >= -1.0), "the shafts darkened the frame");

    // no stepping banding at the default step count: it draws within a few levels of the finest one
    let default_steps = SysRecordSunShafts::default().settings.steps;
    scene.ledgers[0].write::<SysRecordSunShafts>(|s| s.settings.steps = 64);
    let fine = scene.frame(&world, "hole fine");
    scene.ledgers[0].write::<SysRecordSunShafts>(|s| s.settings.steps = default_steps);
    let off_by = glow(&on, &fine);
    let worst = off_by.iter().fold(0.0f32, |m, d| m.max(d.abs()));
    let mean = off_by.iter().map(|d| d.abs()).sum::<f32>() / off_by.len() as f32;
    assert!(worst <= 8.0 && mean <= 1.0, "the default step count is {worst} levels (mean {mean}) off the finest: banding");
}

// a dark square in front of the shaft: the air before it is under the roof, so it stays as it was, while the shaft shows around it
fn foreground_gets_no_glow_from_behind(scene: &mut Scene) {
    let (width, height) = SIZE;
    let mut world = roof_with_a_hole();
    world.push((upright(0.0, 0.0, 3.0, 1.0), Color::new_01(0.1, 0.1, 0.1, 1.0), false));
    scene.shafts(false);
    let off = scene.frame(&world, "foreground off");
    scene.shafts(true);
    let on = scene.frame(&world, "foreground on");
    let added = glow(&on, &off);

    // the square covers the middle of the frame; its pixels away from its edge
    let square: Vec<(u32, u32)> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|(x, y)| (x.abs_diff(width / 2) as f32) < 0.06 * width as f32 && (y.abs_diff(height / 2) as f32) < 0.12 * height as f32)
        .collect();
    assert!(square.len() > 50, "the square is not on screen");
    for (x, y) in &square {
        let g = added[(y * width + x) as usize];
        assert!(g.abs() <= 2.0, "the foreground square got {g} glow at ({x}, {y}) from the air behind it");
    }
    // the shaft still glows below it
    let below = added[((height / 2 + height / 4) * width + width / 2) as usize];
    assert!(below >= 15.0, "the shaft is gone around the foreground square: {below}");
}

fn off_by_default_and_without_shadows(scene: &mut Scene) {
    let world = roof_with_a_hole();
    let defaults = SysRecordSunShafts::default();
    assert!(!defaults.enabled, "sun shafts are on by default");
    scene.ledgers[0].write::<SysRecordSunShafts>(|s| *s = SysRecordSunShafts::default());
    let untouched = scene.frame(&world, "default");
    scene.shafts(false);
    assert!(scene.frame(&world, "disabled") == untouched, "the default record draws differently from a disabled one");

    // without sun shadows there is no shadow map to march, so the frame is as if they were off
    scene.ledgers[0].write::<SysRecordSun>(|sun| sun.cast_shadows = false);
    scene.shafts(false);
    let no_shadows = scene.frame(&world, "no shadows off");
    scene.shafts(true);
    assert!(scene.frame(&world, "no shadows on") == no_shadows, "sun shafts drew without a shadow map");
    scene.ledgers[0].write::<SysRecordSun>(|sun| sun.cast_shadows = true);
    scene.shafts(false);
}

// two seats side by side, each with the hole straight ahead: each half shows its own shaft in its own middle
fn each_seat_marches_its_own_view(device: &'static Device, queue: &'static Queue) {
    let (width, height) = SIZE;
    let mut split = Scene::new(device, queue, 2);
    let world = roof_with_a_hole();
    split.shafts(false);
    let off = split.frame(&world, "split off");
    split.shafts(true);
    let on = split.frame(&world, "split on");
    let added = glow(&on, &off);
    let at = |x: u32| added[((height / 2) * width + x) as usize];
    for half in 0..2 {
        let start = half * width / 2;
        let centre = at(start + width / 4);
        let side = at(start + width / 16).max(at(start + width / 2 - width / 16));
        assert!(centre >= 15.0 && side <= 0.25 * centre, "seat {half} does not show its shaft in its middle: {centre} in the middle, {side} at the sides");
    }
}
