//! The 16-bit float scene target on a real device (lavapipe is enough): light above 1.0 survives fog and bloom until tone mapping, and the displayed frame stays as before.
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    DrawCall, FogSettings, Material, Mesh, SysRecordAntiAliasing, SysRecordBloom, SysRecordFog, SysRecordRendering, SysRecordToneMapping, ToneMappingOperator, ToneMappingSettings,
    data::{material::ShaderDesc, mesh::Vertex},
};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::Arc;

const SIZE: (u32, u32) = (256, 128);
// left and right quad centres, in pixels: a 2 unit quad at z 4 is about 55 pixels wide, and world +x is screen left
const LEFT: (u32, u32) = (SIZE.0 / 2 - 64, SIZE.1 / 2);
const RIGHT: (u32, u32) = (SIZE.0 / 2 + 64, SIZE.1 / 2);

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
                label: Some("scene color test"),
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

// the capture texture is what headless runs and the editor preview read the frame from
fn stand_up_services(device: &'static Device, queue: &'static Queue, capture: &'static Texture) {
    let services: *mut Services = Box::into_raw(Box::new(Services {
        logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
        assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
        gpu: Gpu {
            device: device as *const Device as *const (),
            queue: queue as *const Queue as *const (),
            capture_texture: capture as *const Texture as *const (),
            capture_width: SIZE.0,
            capture_height: SIZE.1,
        },
        fixed_delta_time: 0.0,
    }));
    Services::set(services);
}

fn rgba8_target(device: &Device, label: &str, usage: TextureUsages) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: SIZE.0,
            height: SIZE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage,
        view_formats: &[],
    })
}

// a material on a white texture with a white tint, so the draw call's tint is the light it gives off
fn white_material() -> Arc<Material> {
    let json = r#"{"shader_module_path":"shader_module_unlit","textures":[{"label":"diffuse"}],"colors":[{"label":"tint"}]}"#;
    let mut material = Material::new("scene color test", Arc::new(ShaderDesc::from_bits(&json.as_bytes().to_vec())), false);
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

fn grey(level: f32) -> Color {
    Color::new_01(level, level, level, 1.0)
}

fn read_back(device: &Device, encoder: &mut egui_wgpu::wgpu::CommandEncoder, texture: &Texture) -> egui_wgpu::wgpu::Buffer {
    let (width, height) = SIZE;
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("readback"),
        size: (width * height * 4) as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
        },
        Extent3d { width, height, depth_or_array_layers: 1 },
    );
    buffer
}

fn mapped(device: &Device, buffer: &egui_wgpu::wgpu::Buffer) -> Vec<u8> {
    buffer.slice(..).map_async(MapMode::Read, |_| {});
    device.poll(Maintain::Wait);
    buffer.slice(..).get_mapped_range().to_vec()
}

struct Frame {
    output: Vec<u8>,
    capture: Vec<u8>,
}

// renders one frame with a quad of each light level, left and right; Err(message) on a validation error
fn render(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, capture: &Texture, (left, right): (f32, f32)) -> Result<Frame, String> {
    let (mesh, material) = (quad(), white_material());
    ledgers[0].write::<SysRecordRendering>(|x| {
        x.draw_calls.clear();
        x.draw_calls
            .push(DrawCall::draw_mesh_single(mesh.clone(), material.clone(), at(2.3), grey(left), false));
        x.draw_calls
            .push(DrawCall::draw_mesh_single(mesh.clone(), material.clone(), at(-2.3), grey(right), false));
    });
    let output = rgba8_target(device, "swapchain stand-in", TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
    let view = output.create_view(&TextureViewDescriptor::default());
    device.push_error_scope(ErrorFilter::Validation);
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("scene color test") });
    graphics.render(&output, &view, &mut encoder, ledgers, &mut Vec::new());
    let output_buffer = read_back(device, &mut encoder, &output);
    let capture_buffer = read_back(device, &mut encoder, capture);
    queue.submit(std::iter::once(encoder.finish()));
    if let Some(error) = device.pop_error_scope().block_on() {
        return Err(error.to_string());
    }
    Ok(Frame {
        output: mapped(device, &output_buffer),
        capture: mapped(device, &capture_buffer),
    })
}

fn pixel(pixels: &[u8], (x, y): (u32, u32)) -> [u8; 4] {
    let i = ((y * SIZE.0 + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

// the red channel of an sRGB byte, back in linear light
fn linear(byte: u8) -> f32 {
    let c = byte as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn srgb_byte(linear: f32) -> u8 {
    let c = if linear <= 0.0031308 { linear * 12.92 } else { 1.055 * linear.powf(1.0 / 2.4) - 0.055 };
    (c * 255.0).round() as u8
}

#[test]
fn light_above_one_reaches_tone_mapping_and_the_display_frame_is_unchanged() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the scene color test is skipped");
        return;
    };
    let capture: &'static Texture = Box::leak(Box::new(rgba8_target(device, "capture", TextureUsages::COPY_DST | TextureUsages::COPY_SRC)));
    stand_up_services(device, queue, capture);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);
    let mut frame = |ledgers: &mut Vec<Ledger>, levels: (f32, f32), label: &str| render(&mut graphics, ledgers, device, queue, capture, levels).unwrap_or_else(|e| panic!("the {label} frame failed validation: {e}"));

    // every effect off: the frame is what an 8-bit target gave, a clamp at 1.0 and the default grey clear
    let plain = frame(&mut ledgers, (0.5, 4.0), "plain");
    assert!(pixel(&plain.output, LEFT)[0].abs_diff(srgb_byte(0.5)) <= 1, "a 0.5 quad drew {:?}", pixel(&plain.output, LEFT));
    assert_eq!(pixel(&plain.output, RIGHT), [255, 255, 255, 255], "a 4.0 quad did not clamp at white");
    assert!(pixel(&plain.output, (2, 2))[0].abs_diff(srgb_byte(0.2)) <= 1, "the clear drew {:?}", pixel(&plain.output, (2, 2)));
    assert!(plain.capture == plain.output, "the capture texture does not hold the displayed frame");

    // fog and bloom work on the float frame, and a dimming exposure with no curve shows what reached tone mapping
    ledgers[0].write::<SysRecordFog>(|f| {
        f.enabled = true;
        f.settings = FogSettings { color: Color::black(), start: 1.0, end: 12.0 };
    });
    ledgers[0].write::<SysRecordBloom>(|b| b.enabled = true);
    ledgers[0].write::<SysRecordToneMapping>(|t| {
        t.enabled = true;
        t.settings = ToneMappingSettings { operator: ToneMappingOperator::None, exposure: -3.0 };
    });
    let dimmed = frame(&mut ledgers, (1.0, 4.0), "dimmed");
    let (one, four) = (linear(pixel(&dimmed.output, LEFT)[0]), linear(pixel(&dimmed.output, RIGHT)[0]));
    // a clamped frame would show both quads alike; the glow and fog keep the ratio near 4
    assert!(four > 3.0 * one && one > 0.02, "light above 1.0 did not survive fog and bloom: {four} vs {one} for the 1.0 quad");
    assert!(dimmed.capture == dimmed.output, "the capture texture does not hold the tone mapped frame");

    // with every effect but tone mapping off, its curves roll off where the clamp clips
    ledgers[0].write::<SysRecordFog>(|f| f.enabled = false);
    ledgers[0].write::<SysRecordBloom>(|b| b.enabled = false);
    ledgers[0].write::<SysRecordToneMapping>(|t| t.settings = ToneMappingSettings { operator: ToneMappingOperator::Reinhard, exposure: 0.0 });
    let reinhard = frame(&mut ledgers, (2.0, 8.0), "reinhard");
    let (two, eight) = (pixel(&reinhard.output, LEFT)[0], pixel(&reinhard.output, RIGHT)[0]);
    assert!(two.abs_diff(srgb_byte(2.0 / 3.0)) <= 1 && eight.abs_diff(srgb_byte(8.0 / 9.0)) <= 1, "reinhard did not see the values above 1.0: {two} and {eight}");
    ledgers[0].write::<SysRecordToneMapping>(|t| t.settings.operator = ToneMappingOperator::Aces);
    let aces = frame(&mut ledgers, (2.0, 4.0), "aces");
    let (two, four) = (pixel(&aces.output, LEFT)[0], pixel(&aces.output, RIGHT)[0]);
    assert!(two < four && four < 255, "aces did not roll off the highlights: {two} and {four}");

    // tone mapping off with an effect after it: anti aliasing sees the frame clamped at 1.0, as before
    ledgers[0].write::<SysRecordToneMapping>(|t| t.enabled = false);
    ledgers[0].write::<SysRecordAntiAliasing>(|a| a.enabled = true);
    let smoothed = frame(&mut ledgers, (0.5, 4.0), "anti aliased");
    assert_eq!(pixel(&smoothed.output, RIGHT), [255, 255, 255, 255], "the 4.0 quad did not clamp before anti aliasing");
    assert!(pixel(&smoothed.output, LEFT)[0].abs_diff(srgb_byte(0.5)) <= 1, "anti aliasing changed the 0.5 quad: {:?}", pixel(&smoothed.output, LEFT));

    ledgers[0].write::<SysRecordAntiAliasing>(|a| a.enabled = false);
    let plain_again = frame(&mut ledgers, (0.5, 4.0), "plain again");
    assert!(plain_again.output == plain.output, "turning every effect off did not restore the plain frame");
}
