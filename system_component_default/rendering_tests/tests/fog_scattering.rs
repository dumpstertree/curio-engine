//! Fog scattering on a real device (lavapipe is enough): fogged distance blurs while the foreground stays sharp, lights halo only in fog, the sky stays sharp, and fog follows the camera's range.
//! A test binary of its own, because the graphics read the gpu and the frame size from the process-wide Services.

use camera::SysRecordCamera;
use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, FogScatteringResolution, Material, Mesh, SysRecordFog, SysRecordFogScattering, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::Arc;

const SIZE: (u32, u32) = (512, 256);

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
                label: Some("fog scattering test"),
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

// called again to change the frame size: the graphics rebuild their targets when it changes
fn stand_up_services(device: &'static Device, queue: &'static Queue, (width, height): (u32, u32)) {
    let services: *mut Services = Box::into_raw(Box::new(Services {
        logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
        assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
        gpu: Gpu {
            device: device as *const Device as *const (),
            queue: queue as *const Queue as *const (),
            capture_texture: std::ptr::null(),
            capture_width: width,
            capture_height: height,
        },
        fixed_delta_time: 0.0,
    }));
    Services::set(services);
}

// a material on a white texture with a white tint, so it draws at full brightness
fn white_material(shader_module_path: &str) -> Arc<Material> {
    let json = format!(r#"{{"shader_module_path":"{shader_module_path}","textures":[{{"label":"diffuse"}}],"colors":[{{"label":"tint"}}]}}"#);
    let mut material = Material::new("fog scattering test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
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

fn square(x: f32, y: f32, z: f32, size: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, y, z), Quaternion::identity(), Vector3::new(size, size, 1.0))
}

// renders one frame and reads it back as rgba8; Err(message) on a validation error
fn render_and_read(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, (width, height): (u32, u32)) -> Result<Vec<u8>, String> {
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("fog scattering test") });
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

fn row(pixels: &[u8], y: u32) -> Vec<f32> {
    (0..SIZE.0).map(|x| luma(pixels, x, y)).collect()
}

// pixels along the row whose luma sits clearly between the row's darkest and brightest within [from, to): the width of the edges there
fn ramp_width(row: &[f32], from: usize, to: usize) -> usize {
    let span = &row[from..to];
    let (lo, hi) = span
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), l| (lo.min(*l), hi.max(*l)));
    let margin = 0.1 * (hi - lo);
    span.iter()
        .filter(|l| **l > lo + margin && **l < hi - margin)
        .count()
}

struct Scene {
    graphics: Box<SystemComponentDefaultGraphics>,
    ledgers: Vec<Ledger>,
    device: &'static Device,
    queue: &'static Queue,
    mesh: Arc<Mesh>,
    unlit: Arc<Material>,
}

impl Scene {
    fn frame(&mut self, draws: &[(Matrix4x4, Color)], label: &str) -> Vec<u8> {
        let (mesh, unlit) = (self.mesh.clone(), self.unlit.clone());
        self.ledgers[0].write::<SysRecordRendering>(|r| {
            r.draw_calls.clear();
            for (transform, color) in draws {
                r.draw_calls
                    .push(DrawCall::draw_mesh_single(mesh.clone(), unlit.clone(), *transform, *color, false));
            }
        });
        render_and_read(&mut self.graphics, &mut self.ledgers, self.device, self.queue, SIZE).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"))
    }
    fn fog(&mut self, enabled: bool, start: f32, end: f32) {
        self.ledgers[0].write::<SysRecordFog>(|f| {
            f.enabled = enabled;
            f.settings.color = Color::new_01(0.05, 0.05, 0.05, 1.0);
            f.settings.start = start;
            f.settings.end = end;
        });
    }
    fn scatter(&mut self, enabled: bool) {
        self.ledgers[0].write::<SysRecordFogScattering>(|s| s.enabled = enabled);
    }
    fn far_plane(&mut self, far: f32) {
        self.ledgers[0].write::<SysRecordCamera>(|c| {
            c.cameras.position = Vector3::zero();
            c.cameras.rotation = Quaternion::identity();
            c.cameras.znear = 0.1;
            c.cameras.zfar = far;
        });
    }
}

// one test, so the two scenes do not race on the process-wide Services
#[test]
fn fog_scattering_and_the_camera_range() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the fog scattering test is skipped");
        return;
    };
    stand_up_services(device, queue, SIZE);
    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);
    let mut scene = Scene {
        graphics,
        ledgers,
        device,
        queue,
        mesh: quad(),
        unlit: white_material("shader_module_unlit"),
    };
    // every mix of the cost settings must still soften the distance, halo lights and leave the rest alone
    let mut looks = Vec::new();
    for resolution in [FogScatteringResolution::Quarter, FogScatteringResolution::Half] {
        for fast_upsample in [true, false] {
            scene.ledgers[0].write::<SysRecordFogScattering>(|s| {
                s.settings.resolution = resolution;
                s.settings.fast_upsample = fast_upsample;
            });
            looks.push(scatters_light_in_the_distance_only(&mut scene));
            scene.scatter(false);
        }
    }
    for (i, a) in looks.iter().enumerate() {
        for b in &looks[i + 1..] {
            assert!(a != b, "two cost settings drew the same frame, so one of them does nothing");
        }
    }
    follows_the_camera_far_plane(&mut scene);
}

// returns the scattered far-square frame, to compare settings
fn scatters_light_in_the_distance_only(scene: &mut Scene) -> Vec<u8> {
    scene.far_plane(512.0);
    let (width, height) = SIZE;
    let mid = height / 2;

    // a white square near the camera on the left, a white square far away on the right, and a dark wall behind both
    let wall = (square(0.0, 0.0, 90.0, 400.0), Color::new_01(0.1, 0.1, 0.1, 1.0));
    let near = (square(-2.0, 0.0, 4.0, 1.5), Color::white());
    let far = (square(25.0, 0.0, 60.0, 15.0), Color::white());
    let world = [wall, near, far];
    let far_span = (width as usize * 5 / 8 - 10, width as usize * 7 / 8 + 10);

    // off by default: fog alone draws the same with the scattering record untouched
    scene.fog(true, 10.0, 100.0);
    let fogged = scene.frame(&world, "fog only");
    let fogged_row = row(&fogged, mid);
    assert!(ramp_width(&fogged_row, far_span.0, far_span.1) <= 4, "the far square's edges are soft without scattering: {:?}", &fogged_row[far_span.0..far_span.1]);

    // on: the far square's edges spread over many pixels, the near square is untouched
    scene.scatter(true);
    let scattered = scene.frame(&world, "scattered");
    let scattered_row = row(&scattered, mid);
    let soft = ramp_width(&scattered_row, far_span.0, far_span.1);
    assert!(soft >= 12, "the far square is still sharp in the fog: {soft} ramp pixels, {:?}", &scattered_row[far_span.0..far_span.1]);
    // the only pixels fog leaves pure white are the near square's
    let near_pixels: Vec<(u32, u32)> = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|(x, y)| luma(&fogged, *x, *y) >= 254.5)
        .collect();
    assert!(near_pixels.len() > 500, "the near square is not on screen: {} pixels", near_pixels.len());
    for (x, y) in near_pixels {
        assert_eq!(luma(&scattered, x, y), luma(&fogged, x, y), "the unfogged near square changed at ({x}, {y})");
    }

    // in proportion to the fog: thinner fog over the far square blurs it less
    let change = |a: &[f32], b: &[f32]| {
        a[far_span.0..far_span.1]
            .iter()
            .zip(&b[far_span.0..far_span.1])
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
    };
    let thick = change(&scattered_row, &fogged_row);
    scene.fog(true, 10.0, 300.0);
    scene.scatter(false);
    let thin_fogged = row(&scene.frame(&world, "thin fog only"), mid);
    scene.scatter(true);
    let thin_scattered = row(&scene.frame(&world, "thin fog scattered"), mid);
    let thin = change(&thin_scattered, &thin_fogged);
    assert!(thin > 0.0 && thin < 0.75 * thick, "thinner fog did not blur less: {thin} vs {thick}");

    // off again changes nothing
    scene.fog(true, 10.0, 100.0);
    scene.scatter(false);
    assert!(scene.frame(&world, "scattering off") == fogged, "turning scattering off did not restore the fogged frame");

    // a bright light half way into the fog halos onto the wall around it; the same light with no fog does not
    let light = (square(0.0, 0.0, 30.0, 1.0), Color::new_01(20.0, 20.0, 20.0, 1.0));
    let lit_world = [wall, light];
    scene.fog(true, 0.0, 60.0);
    let light_fogged = scene.frame(&lit_world, "light in fog");
    scene.scatter(true);
    let light_scattered = scene.frame(&lit_world, "light in scattering fog");
    let lit_row = row(&light_fogged, mid);
    let edge = width as usize / 2
        + lit_row[width as usize / 2..]
            .iter()
            .position(|l| *l < 250.0)
            .expect("the light reaches the frame's edge");
    let away = edge + (0.04 * height as f32) as usize;
    let halo = luma(&light_scattered, away as u32, mid) - luma(&light_fogged, away as u32, mid);
    assert!(halo >= 10.0, "the light has no halo in the fog: {halo} brighter {away} pixels out");

    scene.fog(false, 0.0, 60.0);
    scene.scatter(false);
    let no_fog = scene.frame(&lit_world, "light without fog");
    scene.scatter(true);
    assert!(scene.frame(&lit_world, "light without fog, scattering on") == no_fog, "scattering changed the frame with fog off");

    // the sky (cleared depth) is left sharp: no wall, so the far square stands against the sky
    scene.fog(true, 10.0, 100.0);
    scene.scatter(false);
    let sky_fogged = scene.frame(&[near, far], "sky fog only");
    scene.scatter(true);
    let sky_scattered = scene.frame(&[near, far], "sky scattered");
    for x in [2, width - 3, far_span.1 as u32 + 4] {
        for y in [2, mid, height - 3] {
            assert_eq!(luma(&sky_scattered, x, y), luma(&sky_fogged, x, y), "the sky changed at ({x}, {y})");
        }
    }
    assert!(sky_scattered != sky_fogged, "the far square against the sky was not blurred");
    scattered
}

fn follows_the_camera_far_plane(scene: &mut Scene) {
    let (width, height) = SIZE;

    // a white square 4 units away in red fog from 3 to 5: half fogged, whatever the far plane
    let world = [(square(0.0, 0.0, 4.0, 2.0), Color::white())];
    scene.ledgers[0].write::<SysRecordFog>(|f| {
        f.enabled = true;
        f.settings.color = Color::red();
        f.settings.start = 3.0;
        f.settings.end = 5.0;
    });
    let mut middles = Vec::new();
    for far in [8.0, 512.0, 5000.0] {
        scene.far_plane(far);
        let pixels = scene.frame(&world, "far plane");
        let i = (((height / 2) * width + width / 2) * 4) as usize;
        middles.push((far, [pixels[i], pixels[i + 1], pixels[i + 2]]));
    }
    for (far, [r, g, b]) in &middles {
        assert_eq!(*r, 255, "far plane {far}: {middles:?}");
        assert!(*g > 100 && *g < 230 && g == b, "far plane {far} does not put the square half way into the fog: {middles:?}");
        for (_, other) in &middles {
            assert!((*g as i32 - other[1] as i32).abs() <= 2, "the fog moved with the far plane: {middles:?}");
        }
    }
}
