//! Ambient occlusion on a real device (lavapipe is enough): SysRecordAmbientOcclusion darkens a crease from the 3D pass's depth, frame to frame.
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordAmbientOcclusion, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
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
                label: Some("ambient occlusion test"),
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

// a material on a white texture with a white tint, so it draws at full brightness
fn white_material(shader_module_path: &str) -> Arc<Material> {
    let json = format!(r#"{{"shader_module_path":"{shader_module_path}","textures":[{{"label":"diffuse"}}],"colors":[{{"label":"tint"}}]}}"#);
    let mut material = Material::new("ambient occlusion test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
    material.set_texture_with_label(Some(Arc::new(TextureAsset::new_from_buffer(Some("white"), 1, 1, &[255, 255, 255, 255]))), "diffuse");
    material.finalize();
    Arc::new(material)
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("ambient occlusion test") });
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

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * SIZE.0 + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

// a quad through four corners, wound both ways so culling cannot hide it
fn quad(corners: [[f32; 3]; 4]) -> Arc<Mesh> {
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0, 1.0, 1.0, 1.0], [0.5, 0.5], [0.0, 0.0]))
        .collect();
    Arc::new(Mesh::new("quad".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()))
}

// summed rgb over a block of rows across the middle of the frame
fn brightness(pixels: &[u8], rows: std::ops::Range<u32>) -> u32 {
    let mut sum = 0;
    for y in rows {
        for x in SIZE.0 / 2 - 16..SIZE.0 / 2 + 16 {
            let p = pixel(pixels, x, y);
            sum += p[0] as u32 + p[1] as u32 + p[2] as u32;
        }
    }
    sum
}

#[test]
fn ambient_occlusion_darkens_a_crease_and_follows_its_record() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the ambient occlusion test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);

    // a white wall at z 4 standing on a white floor at y -1: unlit, so only occlusion can shade the crease
    let wall = quad([[-8.0, -1.0, 4.0], [8.0, -1.0, 4.0], [8.0, 4.0, 4.0], [-8.0, 4.0, 4.0]]);
    let floor = quad([[-8.0, -1.0, 0.5], [8.0, -1.0, 0.5], [8.0, -1.0, 4.0], [-8.0, -1.0, 4.0]]);
    let unlit = white_material("shader_module_unlit");
    let identity = Matrix4x4::new(Vector3::zero(), Quaternion::identity(), Vector3::one());
    let mut frame = |ledgers: &mut Vec<Ledger>, label: &str| {
        // the habits refill the draw calls every tick; the graphics plugin does not clear them
        ledgers[0].write::<SysRecordRendering>(|x| {
            x.draw_calls.clear();
            for mesh in [&wall, &floor] {
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(mesh.clone(), unlit.clone(), identity.clone(), Color::white(), false));
            }
        });
        render_and_read(&mut graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"))
    };

    let off = frame(&mut ledgers, "occlusion off");
    ledgers[0].write::<SysRecordAmbientOcclusion>(|a| a.enabled = true);
    let on = frame(&mut ledgers, "occlusion on");
    ledgers[0].write::<SysRecordAmbientOcclusion>(|a| a.settings.intensity = 0.0);
    let none = frame(&mut ledgers, "zero intensity");
    ledgers[0].write::<SysRecordAmbientOcclusion>(|a| {
        a.settings.intensity = 1.0;
        a.enabled = false;
    });
    let off_again = frame(&mut ledgers, "occlusion off again");

    // the crease (y -1 at z 4) lands about 92 rows down with the default 60 degree camera on a 128 row frame
    let crease = 86..94;
    let open_wall = 50..70;
    let channels = 32 * 8 * 3;
    assert!(
        brightness(&on, crease.clone()) + channels * 8 < brightness(&off, crease.clone()),
        "occlusion did not darken the crease: {} vs {} off",
        brightness(&on, crease.clone()),
        brightness(&off, crease.clone())
    );
    assert_eq!(brightness(&on, open_wall.clone()), brightness(&off, open_wall), "the flat open wall was darkened");
    assert!(none == off, "zero intensity still changed the frame");
    assert!(off_again == off, "turning occlusion off did not restore the plain frame");
}
