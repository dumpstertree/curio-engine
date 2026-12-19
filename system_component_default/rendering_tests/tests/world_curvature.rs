//! World curvature on a real device (lavapipe is enough): its record bends the drawn world down with distance from the camera.
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, Mesh, SysRecordRendering, SysRecordWorldCurvature, WorldCurvatureSettings,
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
                label: Some("world curvature test"),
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
    let mut material = Material::new("world curvature test", Arc::new(ShaderDesc::from_bits(&json.into_bytes())), false);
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

fn at(x: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, 0.0, 4.0), Quaternion::identity(), Vector3::new(2.0, 2.0, 1.0))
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("world curvature test") });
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

// lit with no lights draws the red quad at ambient brightness only, so red is judged by hue
fn is_red(p: [u8; 4]) -> bool {
    p[0] > 60 && p[1] < 30
}

// the lowest row of the centre column that is red, if any
fn lowest_red_row(pixels: &[u8]) -> Option<u32> {
    (0..SIZE.1)
        .rev()
        .find(|&y| is_red(pixel(pixels, SIZE.0 / 2, y)))
}

#[test]
fn world_curvature_bends_the_world_down_with_distance() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the world curvature test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);

    let mesh = quad();
    for shader in ["shader_module_unlit", "shader_module_lit"] {
        let material = white_material(shader);
        let mut frame = |ledgers: &mut Vec<Ledger>, label: &str| {
            ledgers[0].write::<SysRecordRendering>(|x| {
                x.draw_calls.clear();
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(mesh.clone(), material.clone(), at(0.0), Color::red(), false));
            });
            render_and_read(&mut graphics, ledgers, device, queue).unwrap_or_else(|e| panic!("the {shader} {label} frame failed validation: {e}"))
        };
        let centre = |pixels: &[u8]| pixel(pixels, SIZE.0 / 2, SIZE.1 / 2);

        ledgers[0].write::<SysRecordWorldCurvature>(|c| *c = SysRecordWorldCurvature::default());
        let flat = frame(&mut ledgers, "flat");
        assert!(is_red(centre(&flat)), "{shader}: the quad is not at the centre: {:?}", centre(&flat));

        // strengths set but the record off: nothing bends
        ledgers[0].write::<SysRecordWorldCurvature>(|c| c.settings = WorldCurvatureSettings { strength_x: 0.1, strength_z: 0.1 });
        let off = frame(&mut ledgers, "off");
        assert!(off == flat, "{shader}: a disabled curvature changed the frame");

        // the quad is 4 units ahead on z, so it drops by 0.1 * 16 = 1.6 units, more than its half height
        ledgers[0].write::<SysRecordWorldCurvature>(|c| {
            c.enabled = true;
            c.settings = WorldCurvatureSettings { strength_x: 0.0, strength_z: 0.1 };
        });
        let bent = frame(&mut ledgers, "bent on z");
        assert!(!is_red(centre(&bent)), "{shader}: bending on z did not move the quad off the centre: {:?}", centre(&bent));
        let (flat_low, bent_low) = (lowest_red_row(&flat).unwrap(), lowest_red_row(&bent).expect("the bent quad left the frame"));
        assert!(bent_low > flat_low, "{shader}: the bent quad is not lower on screen: row {bent_low} vs {flat_low}");

        // straight ahead the x offset is at most the quad's half width, so a bend on x barely moves it
        ledgers[0].write::<SysRecordWorldCurvature>(|c| c.settings = WorldCurvatureSettings { strength_x: 0.1, strength_z: 0.0 });
        let bent_x = frame(&mut ledgers, "bent on x");
        assert!(is_red(centre(&bent_x)), "{shader}: a bend on x moved a quad straight ahead off the centre");

        // a negative strength bends the world up instead
        ledgers[0].write::<SysRecordWorldCurvature>(|c| c.settings = WorldCurvatureSettings { strength_x: 0.0, strength_z: -0.1 });
        let up = frame(&mut ledgers, "bent up");
        assert!(!is_red(centre(&up)), "{shader}: bending up did not move the quad off the centre");
        let up_low = lowest_red_row(&up).expect("the quad bent up left the frame");
        assert!(up_low < flat_low, "{shader}: the quad bent up is not higher on screen: row {up_low} vs {flat_low}");
    }
}
