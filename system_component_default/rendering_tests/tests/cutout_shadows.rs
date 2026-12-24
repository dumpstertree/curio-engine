//! Shadows cut out by a caster's picture, on a real device (lavapipe is enough): a see-through leaf card casts no shadow
//! from the sun or a lamp when its material asks for it, and an opaque one still does (f-2va7).

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
use lighting::{DrawCallLight, LightType, SysRecordLights, SysRecordPointShadows, SysRecordSun};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::Arc;

const SIZE: (u32, u32) = (192, 128);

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
                label: Some("point shadows test"),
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

// a lit material whose texture is the one pixel `rgba`, its shadow cut out by it when `cutout` is set
fn material(rgba: [u8; 4], cutout: bool) -> Arc<Material> {
    let json = r#"{"shader_module_path":"shader_module_lit","textures":[{"label":"diffuse"}],"colors":[{"label":"tint"}]}"#;
    let mut material = Material::new("cutout shadows test", Arc::new(ShaderDesc::from_bits(&json.as_bytes().to_vec())), false);
    material.set_texture_with_label(Some(Arc::new(TextureAsset::new_from_buffer(Some("pixel"), 1, 1, &rgba))), "diffuse");
    material.cutout_shadows = cutout;
    material.finalize();
    Arc::new(material)
}

// a unit quad in the xy plane, two-sided so culling cannot hide it
fn quad() -> Arc<Mesh> {
    let corners = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0, 1.0, 1.0, 1.0], [0.5, 0.5], [0.0, 0.0]))
        .collect();
    Arc::new(Mesh::new("quad".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()))
}

fn at(x: f32, y: f32, z: f32, scale: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, y, z), Quaternion::identity(), Vector3::new(scale, scale, 1.0))
}

// a wall that does not cast, and the card (if any) in front of it, lit by the sun or by `lamp`
fn frame(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, card: Option<Arc<Material>>, lamp: bool) -> Vec<u8> {
    let (mesh, wall) = (quad(), material([255, 255, 255, 255], false));
    ledgers[0].write::<SysRecordSun>(|sun| {
        sun.cast_shadows = !lamp;
        sun.direction = Vector3::new(0.5, 0.0, 1.0);
        sun.color = if lamp { Color::black() } else { Color::white() };
    });
    ledgers[0].write::<SysRecordRendering>(|x| {
        x.draw_calls
            .push(DrawCall::draw_mesh_single(mesh.clone(), wall, at(0.0, 0.0, 8.0, 30.0), Color::white(), false));
        if let Some(card) = card {
            x.draw_calls
                .push(DrawCall::draw_mesh_single(mesh.clone(), card, at(0.0, 0.0, 4.0, 1.5), Color::white(), true));
        }
    });
    if lamp {
        ledgers[0].write::<SysRecordPointShadows>(|x| x.settings.max_lights = 1);
        let light = DrawCallLight {
            light_type: LightType::Point,
            position: [0.0, 0.0, 2.0],
            color: [1.0, 1.0, 1.0],
            intensity: 2.0,
            radius: 9.0,
            cast_shadows: true,
            ..Default::default()
        };
        ledgers[0].write::<SysRecordLights>(|x| x.all_lights.push(light));
    }
    render_and_read(graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the frame failed validation: {}", e))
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("cutout shadows test") });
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

fn changed(a: &[u8], b: &[u8], tolerance: u8) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(p, q)| {
            p.iter()
                .zip(q.iter())
                .any(|(x, y)| x.abs_diff(*y) > tolerance)
        })
        .count()
}

#[test]
fn shadows_follow_a_cut_out_picture() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the cutout shadows test is skipped");
        return;
    };
    stand_up_services(device, queue);
    for lamp in [false, true] {
        let light = if lamp { "a lamp" } else { "the sun" };
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers = vec![Ledger::new(network)];
        let mut graphics = SystemComponentDefaultGraphics::new();
        let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
        graphics.set_formation(&mut ledgers, &formation);
        ledgers[0].write::<camera::SysRecordCamera>(|c| {
            c.cameras.position = Vector3::zero();
            c.cameras.rotation = Quaternion::from_look_rotation(Vector3::forward(), Vector3::up());
        });
        let mut frame = |card| frame(&mut graphics, &mut ledgers, device, queue, card, lamp);
        let empty = frame(None);
        let cut_clear = frame(Some(material([255, 255, 255, 0], true)));
        assert!(changed(&empty, &cut_clear, 2) == 0, "a see-through card cut out by its picture threw a shadow from {light}");
        let solid_clear = frame(Some(material([255, 255, 255, 0], false)));
        assert!(changed(&empty, &solid_clear, 8) > 20, "a see-through card that is not cut out should still cast a solid shadow from {light}, as before");
        let cut_opaque = frame(Some(material([255, 255, 255, 255], true)));
        assert!(changed(&empty, &cut_opaque, 8) > 20, "an opaque card cut out by its picture threw no shadow from {light}");
    }
}
