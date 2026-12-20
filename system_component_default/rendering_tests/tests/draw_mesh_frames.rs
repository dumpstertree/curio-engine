//! RenderFeatureDrawMesh on a real device (f-7vst): with every camera's instances gathered into one upload per buffer,
//! scratch reused across frames and buffers grown geometrically, frames that add instances draw and count the same.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, Material, MaterialShader, Mesh, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::{Arc, OnceLock};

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
                label: Some("split screen instances test"),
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

// one device and Services for the whole file: the process-wide Services and the shader LazyLocks keep the first device's objects
fn shared_device() -> Option<(&'static Device, &'static Queue)> {
    static SHARED: OnceLock<Option<(&'static Device, &'static Queue)>> = OnceLock::new();
    *SHARED.get_or_init(|| {
        let shared = device();
        if let Some((device, queue)) = shared {
            stand_up_services(device, queue);
        }
        shared
    })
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

// a smaller quad, so one material draws two different meshes
fn small_quad() -> Arc<Mesh> {
    let corners = [[-0.25, -0.25, 0.0], [0.25, -0.25, 0.0], [0.25, 0.25, 0.0], [-0.25, 0.25, 0.0]];
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0, 1.0, 1.0, 1.0], [0.5, 0.5], [0.0, 0.0]))
        .collect();
    Arc::new(Mesh::new("small quad".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()))
}

fn at(x: f32, y: f32, z: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, y, z), Quaternion::identity(), Vector3::new(2.0, 2.0, 1.0))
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("split screen instances test") });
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

fn is_red(p: [u8; 4]) -> bool {
    p[0] > 150 && p[1] < 80 && p[2] < 80
}

fn is_blue(p: [u8; 4]) -> bool {
    p[2] > 150 && p[0] < 80 && p[1] < 80
}

fn is_green(p: [u8; 4]) -> bool {
    p[1] > 150 && p[0] < 80 && p[2] < 80
}

#[test]
fn materials_resolve_their_shader_once() {
    if shared_device().is_none() {
        println!("no gpu adapter: the material shader test is skipped");
        return;
    }
    assert_eq!(white_material("shader_module_lit").shader_kind(), MaterialShader::Lit);
    assert_eq!(white_material("shader_module_unlit").shader_kind(), MaterialShader::Unlit);
    let instance = white_material("shader_module_unlit").instantiate("copy");
    assert_eq!(instance.shader_kind(), MaterialShader::Unlit);
}

#[test]
fn frames_that_add_instances_draw_and_count_the_same() {
    let Some((device, queue)) = shared_device() else {
        println!("no gpu adapter: the draw mesh frames test is skipped");
        return;
    };

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network.clone()), Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![
        Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::new(0.5, 1.0)), Vec::new(), NetworkModes::LocalHost),
        Seat::new(GraphicsMapping::new(Vector2::new(0.5, 0.0), Vector2::one()), Vec::new(), NetworkModes::LocalHost),
    ]);
    graphics.set_formation(&mut ledgers, &formation);

    let (quad, small) = (quad(), small_quad());
    let (unlit_a, unlit_b) = (white_material("shader_module_unlit"), white_material("shader_module_unlit"));
    // each frame adds one culled and one hidden-but-drawn instance, so the instance buffers have to grow while
    // two draw calls with different tints share a batch and another batch sits between them in submission order
    for frame in 1..=6usize {
        let culled: Vec<Matrix4x4> = (0..frame).map(|i| at(i as f32, 0.0, -10.0)).collect();
        let hidden: Vec<Matrix4x4> = (0..frame).map(|i| at(i as f32 * 0.1, 0.0, 30.0)).collect();
        for ledger in ledgers.iter_mut() {
            ledger.write::<SysRecordRendering>(|x| {
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(quad.clone(), unlit_a.clone(), at(2.0, 0.0, 8.0), Color::blue(), false));
                x.draw_calls
                    .push(DrawCall::draw_mesh_instanced(small.clone(), unlit_b.clone(), vec![at(-1.0, -1.0, 5.0), at(1.0, -1.0, 5.0)], Color::green(), false));
                x.draw_calls
                    .push(DrawCall::draw_mesh_instanced(quad.clone(), unlit_a.clone(), culled.clone(), Color::red(), false));
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(quad.clone(), unlit_a.clone(), at(0.0, 0.0, 4.0), Color::red(), false));
                x.draw_calls
                    .push(DrawCall::draw_mesh_instanced(small.clone(), unlit_b.clone(), hidden.clone(), Color::green(), false));
            });
        }

        let pixels = render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap_or_else(|e| panic!("frame {frame} failed validation: {e}"));

        let (width, height) = SIZE;
        for (seat, centre_x) in [(0, width / 4), (1, width * 3 / 4)] {
            let centre = pixel(&pixels, centre_x, height / 2);
            assert!(is_red(centre), "frame {frame} seat {seat}: the nearest red quad should draw in the middle, got {:?}", centre);
            let peeking = pixel(&pixels, centre_x - 35, height / 2);
            assert!(is_blue(peeking), "frame {frame} seat {seat}: the far blue quad (same batch, other tint) should show, got {:?}", peeking);
            let small = pixel(&pixels, centre_x - 25, 94);
            assert!(is_green(small), "frame {frame} seat {seat}: a small green quad (other batch) should draw, got {:?}", small);
        }
        for (seat, ledger) in ledgers.iter().enumerate() {
            let record = ledger.read::<SysRecordRendering>();
            assert_eq!(record.drawn_instances, 4 + frame, "frame {frame} seat {seat}: drawn instances");
            assert_eq!(record.culled_instances, frame, "frame {frame} seat {seat}: culled instances");
        }
    }
}
