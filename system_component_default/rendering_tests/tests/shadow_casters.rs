//! The shadow pass on a real device (lavapipe is enough): every caster's shadow comes from its own matrices.
//! The pass keeps one instance buffer across frames and draws each caster at an offset into it (b-ercq).

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordRendering,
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
                label: Some("shadow casters test"),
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
    let mut material = Material::new("tint test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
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

fn at(x: f32, z: f32, scale: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, 0.0, z), Quaternion::identity(), Vector3::new(scale, scale, 1.0))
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("shadow casters test") });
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

// a wall behind two casters, lit from the upper left so each caster throws its shadow onto the wall beside it
fn frame(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, mesh: &Arc<Mesh>, lit: &Arc<Material>, casts: [bool; 2]) -> Vec<u8> {
    ledgers[0].write::<SysRecordSun>(|sun| {
        sun.cast_shadows = true;
        sun.direction = Vector3::new(0.5, 0.0, 1.0);
        sun.color = Color::white();
    });
    ledgers[0].write::<SysRecordRendering>(|x| {
        x.draw_calls
            .push(DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), at(0.0, 8.0, 30.0), Color::white(), false));
        x.draw_calls
            .push(DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), at(-1.5, 4.0, 1.0), Color::white(), casts[0]));
        x.draw_calls
            .push(DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), at(1.5, 4.0, 1.0), Color::white(), casts[1]));
    });
    render_and_read(graphics, ledgers, device, queue).expect("the shadow frame failed validation")
}

// indices of the pixels that differ between two frames
fn changed(a: &[u8], b: &[u8]) -> Vec<usize> {
    a.chunks(4)
        .zip(b.chunks(4))
        .enumerate()
        .filter(|(_, (p, q))| p.iter().zip(q.iter()).any(|(x, y)| x.abs_diff(*y) > 8))
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn each_shadow_caster_draws_its_own_shadow() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the shadow casters test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);

    let mesh = quad();
    let lit = white_material("shader_module_lit");

    // a frame with no casters first, so the instance buffer is created on a later frame
    let none = frame(&mut graphics, &mut ledgers, device, queue, &mesh, &lit, [false, false]);
    let both = frame(&mut graphics, &mut ledgers, device, queue, &mesh, &lit, [true, true]);
    let only_left = frame(&mut graphics, &mut ledgers, device, queue, &mesh, &lit, [true, false]);
    let only_right = frame(&mut graphics, &mut ledgers, device, queue, &mesh, &lit, [false, true]);
    let both_again = frame(&mut graphics, &mut ledgers, device, queue, &mesh, &lit, [true, true]);

    let left_shadow = changed(&none, &only_left);
    let right_shadow = changed(&none, &only_right);
    assert!(!left_shadow.is_empty(), "the left caster threw no shadow");
    assert!(!right_shadow.is_empty(), "the right caster threw no shadow");
    // a caster drawn at another caster's offset would shadow the same pixels
    assert!(left_shadow.iter().all(|i| !right_shadow.contains(i)), "the two casters shadow the same pixels");
    assert_eq!(changed(&both, &both_again), Vec::<usize>::new(), "the same frame rendered twice came out different");
    let mut both_shadows = changed(&none, &both);
    both_shadows.sort();
    let mut expected = [left_shadow, right_shadow].concat();
    expected.sort();
    assert_eq!(both_shadows, expected, "both casters together should shadow exactly what each shadows alone");

    // casters are culled against the sun's shadow map volume, never the camera's: one behind the camera but inside
    // the volume still shadows the wall in view, and one far outside it is skipped without changing the frame
    let behind_camera = DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), at(0.0, -3.0, 1.0), Color::white(), true);
    let outside_volume = DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), at(500.0, 4.0, 1.0), Color::white(), true);
    ledgers[0].write::<SysRecordRendering>(|x| x.draw_calls.push(behind_camera.clone()));
    let with_behind = frame(&mut graphics, &mut ledgers, device, queue, &mesh, &lit, [true, true]);
    assert!(!changed(&both, &with_behind).is_empty(), "the caster behind the camera lost its shadow");
    ledgers[0].write::<SysRecordRendering>(|x| {
        x.draw_calls
            .extend([behind_camera.clone(), outside_volume.clone()])
    });
    let with_both_extra = frame(&mut graphics, &mut ledgers, device, queue, &mesh, &lit, [true, true]);
    {
        let record = ledgers[0].read::<SysRecordRendering>();
        assert_eq!(record.shadow_drawn_instances, 3, "the two casters and the one behind the camera should reach the shadow map");
        assert_eq!(record.shadow_culled_instances, 1, "the caster outside the shadow map volume should be culled");
        assert_eq!(record.culled_instances, 2, "the camera pass should cull the casters behind it and far to the side");
    }
    assert_eq!(changed(&with_behind, &with_both_extra), Vec::<usize>::new(), "the culled caster changed the frame");

    // past the first capacity, back down, then past it again
    for count in [65, 3, 300] {
        ledgers[0].write::<SysRecordRendering>(|x| {
            for i in 0..count {
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), at(i as f32 * 0.01, 4.0, 1.0), Color::white(), true));
            }
        });
        render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap_or_else(|e| panic!("{} casters failed validation: {}", count, e));
    }
}
