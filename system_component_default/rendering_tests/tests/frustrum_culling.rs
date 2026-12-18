//! RenderFeatureDrawMesh on a real device (lavapipe is enough): instances outside the camera frustrum are not drawn.
//! One test in a binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
use lighting::{DrawCallLight, LightType, SysRecordLights};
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
                label: Some("frustrum culling test"),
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

// a material on a white texture, so its colour is only the material colour (white) times the draw call's tint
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

fn at(x: f32, z: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, 0.0, z), Quaternion::identity(), Vector3::new(2.0, 2.0, 1.0))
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("frustrum culling test") });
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

#[test]
fn instances_outside_the_frustrum_are_culled_and_the_rest_still_draw() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the frustrum culling test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);

    let mesh = quad();
    let unlit = white_material("shader_module_unlit");
    // the default camera sits at the origin looking down +z; one quad in view, the rest behind it or far to the side
    let visible = at(0.0, 4.0);
    let hidden = vec![at(0.0, -4.0), at(200.0, 4.0), at(-200.0, 4.0), at(0.0, -40.0)];
    ledgers[0].write::<SysRecordRendering>(|x| {
        x.draw_calls
            .push(DrawCall::draw_mesh_single(mesh.clone(), unlit.clone(), visible, Color::red(), false));
        x.draw_calls
            .push(DrawCall::draw_mesh_instanced(mesh.clone(), unlit.clone(), hidden.clone(), Color::red(), false));
    });

    // one point light in front of the camera, one behind it and one far to the side, each with a small radius
    ledgers[0].write::<SysRecordLights>(|x| {
        for position in [[0.0, 0.0, 3.0], [0.0, 0.0, -10.0], [200.0, 0.0, 4.0]] {
            x.all_lights.push(DrawCallLight {
                light_type: LightType::Point,
                position,
                radius: 2.0,
                color: [1.0, 1.0, 1.0],
                intensity: 1.0,
                ..Default::default()
            });
        }
    });

    let pixels = render_and_read(&mut graphics, &mut ledgers, device, queue).expect("the culled frame failed validation");
    let lights = ledgers[0].read::<SysRecordLights>();
    assert_eq!((lights.visible_lights, lights.culled_lights), (1, 2), "only the point light in view should reach the gpu");
    drop(lights);
    let record = ledgers[0].read::<SysRecordRendering>();
    assert_eq!(record.drawn_instances, 1, "only the quad in front of the camera should be drawn");
    assert_eq!(record.culled_instances, hidden.len(), "every quad outside the frustrum should be culled");

    let centre = pixel(&pixels, SIZE.0 / 2, SIZE.1 / 2);
    assert!(centre[0] > 150 && centre[1] < 80 && centre[2] < 80, "the visible quad should still draw red in the middle, got {:?}", centre);
    drop(record);

    // a frame where every instance is culled skips the batch entirely and must still be a valid frame
    ledgers[0].write::<SysRecordRendering>(|x| {
        x.draw_calls
            .push(DrawCall::draw_mesh_instanced(mesh.clone(), unlit.clone(), hidden.clone(), Color::red(), false));
    });
    render_and_read(&mut graphics, &mut ledgers, device, queue).expect("a frame with every instance culled failed validation");
    let record = ledgers[0].read::<SysRecordRendering>();
    assert_eq!(record.drawn_instances, 0);
    assert_eq!(record.culled_instances, hidden.len());
}
