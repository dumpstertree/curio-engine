//! What sun shafts cost at 1080p, from the gpu pass timer, at each step count; prints the times and writes a frame when SUN_SHAFTS_DUMP is set.
//! Ignored: a measurement, not a check. Run with `cargo test --release -p rendering-tests --test sun_shafts_cost -- --ignored --nocapture`.

use camera::SysRecordCamera;
use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordBloom, SysRecordRendering, SysRecordSunShafts, SysRecordToneMapping,
    data::{material::ShaderDesc, mesh::Vertex},
};
use lighting::SysRecordSun;
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::Arc;

const SIZE: (u32, u32) = (1920, 1080);

// None when the machine has no adapter, or one without timestamp queries
fn device() -> Option<(&'static Device, &'static Queue)> {
    let instance = Instance::new(&InstanceDescriptor { backends: Backends::all(), ..Default::default() });
    let adapter = instance
        .request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .block_on()?;
    if !adapter.features().contains(Features::TIMESTAMP_QUERY) {
        return None;
    }
    println!("adapter: {:?}", adapter.get_info());
    let (device, queue) = adapter
        .request_device(
            &DeviceDescriptor {
                label: Some("sun shafts cost"),
                required_features: Features::TIMESTAMP_QUERY,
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

fn upright(x: f32, y: f32, z: f32, sx: f32, sy: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, y, z), Quaternion::identity(), Vector3::new(sx, sy, 1.0))
}

// a floor and a row of pillars between the camera and a low sun ahead, so shafts fall through the gaps toward the camera
fn pillars() -> Vec<(Matrix4x4, Color, bool)> {
    let mut world = vec![(flat(0.0, 0.0, 20.0, 80.0, 80.0), Color::new_01(0.4, 0.4, 0.4, 1.0), true)];
    for i in -6..=6 {
        world.push((upright(i as f32 * 2.0, 3.0, 14.0, 1.0, 6.0), Color::new_01(0.3, 0.3, 0.3, 1.0), true));
    }
    world.push((upright(0.0, 6.5, 14.0, 26.0, 1.0), Color::new_01(0.3, 0.3, 0.3, 1.0), true));
    world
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("sun shafts cost") });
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

#[test]
#[ignore]
fn sun_shafts_cost_at_1080p() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter with timestamp queries: nothing to measure");
        return;
    };
    stand_up_services(device, queue);
    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    graphics.set_formation(&mut ledgers, &Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]));
    let (mesh, lit) = (quad(), white_material("shader_module_lit"));
    let ledger = &mut ledgers[0];
    ledger.write::<SysRecordCamera>(|c| {
        c.cameras.position = Vector3::new(0.0, 1.5, 0.0);
        c.cameras.rotation = Quaternion::from_angle_axis(Vector3::new(1.0, 0.0, 0.0), -0.12);
        c.cameras.znear = 0.1;
        c.cameras.zfar = 500.0;
    });
    ledger.write::<SysRecordSun>(|sun| {
        sun.cast_shadows = true;
        sun.direction = Vector3::new(0.35, -0.3, -1.0);
        sun.color = Color::new_01(1.0, 0.9, 0.75, 1.0);
        sun.shadow_distance = 40.0;
    });
    ledger.write::<SysRecordToneMapping>(|t| t.enabled = true);
    // on as a yardstick: its time is printed beside the shafts'
    ledger.write::<SysRecordBloom>(|b| b.enabled = true);

    for steps in [0, 16, 24, 32, 64] {
        ledgers[0].write::<SysRecordSunShafts>(|s| {
            s.enabled = steps > 0;
            s.settings.steps = steps;
        });
        let mut shafts = Vec::new();
        let mut bloom = Vec::new();
        let mut frame_totals = Vec::new();
        let mut pixels = Vec::new();
        for _ in 0..12 {
            // the frame clears the draw calls once drawn
            ledgers[0].write::<SysRecordRendering>(|r| {
                for (transform, color, casts) in pillars() {
                    r.draw_calls
                        .push(DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), transform, color, casts));
                }
            });
            pixels = render_and_read(&mut graphics, &mut ledgers, device, queue).expect("a measured frame failed validation");
            graphics.render_submitted();
            device.poll(Maintain::Wait);
            let profile = graphics
                .drain_gpu_profile()
                .expect("the graphics plugin times the gpu");
            if profile.is_measured() {
                frame_totals.push(profile.total_micros);
                for (name, times) in [("post sun shafts", &mut shafts), ("post bloom", &mut bloom)] {
                    if let Some(sample) = profile.samples.iter().find(|x| x.name == name) {
                        times.push(sample.micros);
                    }
                }
            }
        }
        let median = |v: &mut Vec<f64>| {
            v.sort_by(|a, b| a.total_cmp(b));
            v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
        };
        println!(
            "steps {steps:>2}: sun shafts {:>9.1} us, bloom {:>9.1} us, whole frame {:>9.1} us (medians of {} timed frames)",
            median(&mut shafts),
            median(&mut bloom),
            median(&mut frame_totals),
            frame_totals.len()
        );
        if let Ok(folder) = std::env::var("SUN_SHAFTS_DUMP") {
            std::fs::write(format!("{folder}/cost_steps_{steps}_{}x{}.rgba", SIZE.0, SIZE.1), &pixels).expect("the dump folder is writable");
        }
    }
}
