//! Point light shadows on a real device (lavapipe is enough): walls stop a shadowed light, every cube face casts,
//! shadows are off by default, the budget holds, and an unchanged light reuses its shadow (f-637w).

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

// a lit material on a white texture, so a pixel's brightness is its lighting
fn white_material() -> Arc<Material> {
    let json = r#"{"shader_module_path":"shader_module_lit","textures":[{"label":"diffuse"}],"colors":[{"label":"tint"}]}"#;
    let mut material = Material::new("point shadows test", Arc::new(ShaderDesc::from_bits(&json.as_bytes().to_vec())), false);
    material.set_texture_with_label(Some(Arc::new(TextureAsset::new_from_buffer(Some("white"), 1, 1, &[255, 255, 255, 255]))), "diffuse");
    material.finalize();
    Arc::new(material)
}

// a unit quad in the xy plane facing -z, two-sided so culling cannot hide it
fn quad() -> Arc<Mesh> {
    let corners = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0, 1.0, 1.0, 1.0], [0.5, 0.5], [0.0, 0.0]))
        .collect();
    Arc::new(Mesh::new("quad".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()))
}

fn point_light(position: Vector3, radius: f32, cast_shadows: bool) -> DrawCallLight {
    DrawCallLight {
        light_type: LightType::Point,
        position: [position.x, position.y, position.z],
        color: [1.0, 1.0, 1.0],
        intensity: 2.0,
        radius,
        cast_shadows,
        ..Default::default()
    }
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
    fn new(device: &'static Device, queue: &'static Queue) -> Scene {
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers = vec![Ledger::new(network)];
        let mut graphics = SystemComponentDefaultGraphics::new();
        let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
        graphics.set_formation(&mut ledgers, &formation);
        // no sun, so only the point lights and the ambient light the scene
        ledgers[0].write::<SysRecordSun>(|sun| {
            sun.cast_shadows = false;
            sun.color = Color::black();
        });
        Scene {
            graphics,
            ledgers,
            device,
            queue,
            mesh: quad(),
            lit: white_material(),
        }
    }

    fn look(&mut self, position: Vector3, forward: Vector3, up: Vector3) {
        self.ledgers[0].write::<camera::SysRecordCamera>(|c| {
            c.cameras.position = position;
            c.cameras.rotation = Quaternion::from_look_rotation(forward, up);
        });
    }

    // renders the quads (matrices) lit by the lights and reads the frame back as rgba8
    fn frame(&mut self, quads: &[Matrix4x4], lights: &[DrawCallLight]) -> Vec<u8> {
        let (mesh, lit) = (self.mesh.clone(), self.lit.clone());
        self.ledgers[0].write::<SysRecordRendering>(|x| {
            for m in quads {
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), *m, Color::white(), true));
            }
        });
        self.ledgers[0].write::<SysRecordLights>(|x| x.all_lights.extend(lights.iter().cloned()));
        render_and_read(&mut self.graphics, &mut self.ledgers, self.device, self.queue).unwrap_or_else(|e| panic!("the frame failed validation: {}", e))
    }

    fn lights_record(&self) -> (usize, usize) {
        let record = self.ledgers[0].read::<SysRecordLights>();
        (record.shadowed_lights, record.shadow_lights_drawn)
    }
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("point shadows test") });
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

fn red(pixels: &[u8], x: u32, y: u32) -> u8 {
    pixels[((y * SIZE.0 + x) * 4) as usize]
}

// largest red difference between two frames over the columns in `columns`
fn largest_change(a: &[u8], b: &[u8], columns: std::ops::Range<u32>) -> u8 {
    let mut largest = 0;
    for y in 0..SIZE.1 {
        for x in columns.clone() {
            largest = largest.max(red(a, x, y).abs_diff(red(b, x, y)));
        }
    }
    largest
}

// average red over a block of columns, all rows
fn average(pixels: &[u8], columns: std::ops::Range<u32>) -> f32 {
    let mut sum = 0.0;
    let mut count = 0.0;
    for y in 0..SIZE.1 {
        for x in columns.clone() {
            sum += red(pixels, x, y) as f32;
            count += 1.0;
        }
    }
    sum / count
}

fn back_wall() -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(0.0, 0.0, 10.0), Quaternion::identity(), Vector3::new(40.0, 40.0, 1.0))
}

// a wall in the yz plane at x = 0, from z = 5 to z = 11, seen edge on from the camera at the origin
fn divider() -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(0.0, 0.0, 8.0), Quaternion::from_look_rotation(Vector3::right(), Vector3::up()), Vector3::new(6.0, 40.0, 1.0))
}

#[test]
fn point_light_shadows() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the point shadows test is skipped");
        return;
    };
    stand_up_services(device, queue);
    let mut scene = Scene::new(device, queue);
    scene.look(Vector3::zero(), Vector3::forward(), Vector3::up());

    // ---------- a wall stops a shadowed light; off by default, nothing changes ----------
    let lamp = Vector3::new(-2.0, 0.0, 8.0);
    let unlit = scene.frame(&[back_wall(), divider()], &[]);
    let open_room = scene.frame(&[back_wall()], &[point_light(lamp, 6.0, false)]);
    let unshadowed = scene.frame(&[back_wall(), divider()], &[point_light(lamp, 6.0, false)]);
    assert_eq!(scene.lights_record().0, 0, "a light with cast_shadows off should get no shadow");
    let shadowed = scene.frame(&[back_wall(), divider()], &[point_light(lamp, 6.0, true)]);
    assert_eq!(scene.lights_record(), (1, 1), "the shadow-casting light should get a shadow and draw it");

    // the divider is edge on at the centre column; the halves either side of it are the two rooms
    let (left, right) = (0..SIZE.0 / 2 - 4, SIZE.0 / 2 + 4..SIZE.0);
    let (lamp_side, far_side) = if average(&unshadowed, left.clone()) > average(&unshadowed, right.clone()) { (left, right) } else { (right, left) };
    assert_eq!(largest_change(&open_room, &unshadowed, far_side.clone()), 0, "with cast_shadows off the far room should be lit exactly as with no wall");
    assert!(average(&unshadowed, far_side.clone()) > average(&unlit, far_side.clone()) + 10.0, "the unshadowed light should leak into the far room for this test to mean anything");
    assert!(largest_change(&shadowed, &unlit, far_side.clone()) <= 2, "the shadowed light should not reach the far room at all");
    assert!(largest_change(&shadowed, &unshadowed, lamp_side.clone()) <= 2, "the lamp's own room should be lit as without shadows (no acne)");

    // ---------- every cube face: a caster in front of the light along each axis throws a shadow ----------
    for (axis, up) in [
        (Vector3::right(), Vector3::up()),
        (Vector3::left(), Vector3::up()),
        (Vector3::up(), Vector3::forward()),
        (Vector3::down(), Vector3::forward()),
        (Vector3::forward(), Vector3::up()),
        (Vector3::back(), Vector3::up()),
    ] {
        let center = Vector3::new(3.0, 2.0, -1.0);
        let rotation = Quaternion::from_look_rotation(axis, up);
        scene.look(center - axis * 1.0, axis, up);
        let receiver = Matrix4x4::new(center + axis * 4.0, rotation, Vector3::new(20.0, 20.0, 1.0));
        let caster = Matrix4x4::new(center + axis * 2.0, rotation, Vector3::new(1.0, 1.0, 1.0));
        // off to the side, so the caster's shadow lands beside the caster rather than behind it
        let light = center + up * 1.5;
        let without = scene.frame(&[receiver, caster], &[point_light(light, 9.0, false)]);
        let with = scene.frame(&[receiver, caster], &[point_light(light, 9.0, true)]);
        let darker = (0..SIZE.0 * SIZE.1)
            .filter(|i| {
                let i = (*i * 4) as usize;
                with[i] + 20 < without[i]
            })
            .count();
        assert!(darker > 50, "the caster along {:?} should throw a shadow, only {} pixels darkened", axis, darker);
    }

    // ---------- the budget: the nearest get shadows, the rest light unshadowed ----------
    scene.look(Vector3::zero(), Vector3::forward(), Vector3::up());
    let many: Vec<DrawCallLight> = (0..10)
        .map(|i| point_light(Vector3::new(i as f32 - 5.0, 0.0, 6.0 + i as f32 * 0.5), 6.0, true))
        .collect();
    scene.frame(&[back_wall(), divider()], &many);
    assert_eq!(scene.lights_record().0, 4, "the default budget is four shadowed lights");
    scene.ledgers[0].write::<SysRecordPointShadows>(|x| x.settings.max_lights = 100);
    scene.frame(&[back_wall(), divider()], &many);
    assert_eq!(scene.lights_record().0, lighting::MAX_POINT_SHADOWS, "a budget over the most is clamped");
    scene.ledgers[0].write::<SysRecordPointShadows>(|x| x.settings.max_lights = 0);
    scene.frame(&[back_wall(), divider()], &many);
    assert_eq!(scene.lights_record(), (0, 0), "a budget of 0 shadows nothing");
    scene.ledgers[0].write::<SysRecordPointShadows>(|x| x.settings = Default::default());

    // ---------- an unchanged light and casters reuse the shadow ----------
    let light = [point_light(lamp, 6.0, true)];
    let near_caster = Matrix4x4::new(Vector3::new(-2.0, -1.0, 7.0), Quaternion::identity(), Vector3::one());
    let far_caster = |x: f32| Matrix4x4::new(Vector3::new(x, 0.0, 40.0), Quaternion::identity(), Vector3::one());
    scene.frame(&[back_wall(), divider(), near_caster, far_caster(0.0)], &light);
    let first = scene.frame(&[back_wall(), divider(), near_caster, far_caster(0.0)], &light);
    assert_eq!(scene.lights_record(), (1, 0), "nothing changed, so the shadow should be reused");
    let again = scene.frame(&[back_wall(), divider(), near_caster, far_caster(3.0)], &light);
    assert_eq!(scene.lights_record(), (1, 0), "a caster outside the light's radius moved, so the shadow should still be reused");
    assert_eq!(largest_change(&first, &again, 0..SIZE.0), 0, "a reused shadow should draw the same frame");
    let moved = Matrix4x4::new(Vector3::new(-1.5, -1.0, 7.0), Quaternion::identity(), Vector3::one());
    scene.frame(&[back_wall(), divider(), moved, far_caster(3.0)], &light);
    assert_eq!(scene.lights_record(), (1, 1), "a caster in reach moved, so the shadow should be redrawn");
    scene.frame(&[back_wall(), divider(), moved, far_caster(3.0)], &[point_light(lamp + Vector3::new(0.0, 0.1, 0.0), 6.0, true)]);
    assert_eq!(scene.lights_record(), (1, 1), "the light moved, so the shadow should be redrawn");
}
