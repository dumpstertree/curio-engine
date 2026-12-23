//! A renderer's cast_shadows setting on a real device (lavapipe is enough): off leaves its meshes out of the sun map
//! and the point shadow atlas while they are still drawn and shadowed, and changing it redraws the maps (f-ft6r).

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, Nerve, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{
    Material, Mesh, SysRecordRendering,
    data::{material::ShaderDesc, mesh::Vertex},
};
use gameplay::{built_in::facet::transform::transform3d::Transform3D, context_3d::Context3D, form::Form, static_data::global_ecs::get_global_ecs_instances, traits::field_override::FieldOverride, traits::habit::Habit};
use lighting::{DrawCallLight, LightType, SysRecordLights, SysRecordSun};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use rendering_static::{ModelAsset, RendererStatic};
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
                label: Some("renderer cast shadows test"),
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

// a lit white quad, two-sided so culling cannot hide it, as a model a RendererStatic can hold
fn quad_model() -> Arc<ModelAsset> {
    let json = r#"{"shader_module_path":"shader_module_lit","textures":[{"label":"diffuse"}],"colors":[{"label":"tint"}]}"#;
    let mut material = Material::new("renderer cast shadows test", Arc::new(ShaderDesc::from_bits(&json.as_bytes().to_vec())), false);
    material.set_texture_with_label(Some(Arc::new(TextureAsset::new_from_buffer(Some("white"), 1, 1, &[255, 255, 255, 255]))), "diffuse");
    material.finalize();
    let corners = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
    let vertices = corners
        .iter()
        .map(|p| Vertex::new(*p, [0.0, 0.0, -1.0], [1.0, 1.0, 1.0, 1.0], [0.5, 0.5], [0.0, 0.0]))
        .collect();
    let mesh = Arc::new(Mesh::new("quad".to_string(), vertices, vec![0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2], Matrix4x4::default()));
    Arc::new(ModelAsset::new(vec![mesh], vec![Arc::new(material)]))
}

// renderers spawned as forms, drawn by the rendering_static habit into a real frame
struct Scene {
    graphics: Box<SystemComponentDefaultGraphics>,
    ledgers: Vec<Ledger>,
    nerve: Nerve,
    context: Context3D,
    habit: Box<dyn Habit>,
    model: Arc<ModelAsset>,
    device: &'static Device,
    queue: &'static Queue,
}
impl Scene {
    fn new(device: &'static Device, queue: &'static Queue) -> Scene {
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers = vec![Ledger::new(network.clone())];
        let mut graphics = SystemComponentDefaultGraphics::new();
        let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
        graphics.set_formation(&mut ledgers, &formation);
        ledgers[0].write::<camera::SysRecordCamera>(|c| {
            c.cameras.position = Vector3::zero();
            c.cameras.rotation = Quaternion::from_look_rotation(Vector3::forward(), Vector3::up());
        });
        let habit = get_global_ecs_instances()
            .into_iter()
            .find(|h| h.name() == "rendering_static::habit::habit_update::Instance")
            .expect("the static renderer habit is not registered");
        Scene {
            graphics,
            ledgers,
            nerve: Nerve::new(network),
            context: Context3D::new(std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new()))),
            habit,
            model: quad_model(),
            device,
            queue,
        }
    }

    fn spawn(&mut self, matrix: Matrix4x4, mut renderer: RendererStatic) -> Form {
        renderer.asset = Some(self.model.clone());
        let form = self
            .context
            .spawner("renderer")
            .facet(Transform3D::default())
            .facet(renderer)
            .spawn();
        // the habit draws at the world matrix, which no transform walk runs here to fill in
        form.edit_facet::<Transform3D>(|t| t.ws_matrix = matrix);
        form
    }

    // runs the renderer habit, then renders the frame lit by `lights` and reads it back as rgba8
    fn frame(&mut self, lights: &[DrawCallLight]) -> Vec<u8> {
        self.habit
            .did_tick(&mut self.ledgers[0], &mut self.context, &mut self.nerve);
        self.ledgers[0].write::<SysRecordLights>(|x| x.all_lights.extend(lights.iter().cloned()));
        render_and_read(&mut self.graphics, &mut self.ledgers, self.device, self.queue).unwrap_or_else(|e| panic!("the frame failed validation: {}", e))
    }

    // (instances drawn in the camera pass, instances drawn into the sun map, whether the sun map was redrawn)
    fn sun_record(&self) -> (usize, usize, bool) {
        let record = self.ledgers[0].read::<SysRecordRendering>();
        (record.drawn_instances, record.shadow_drawn_instances, record.shadow_map_drawn)
    }

    // (lights given a shadow, shadows redrawn this frame)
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("renderer cast shadows test") });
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

// how many pixels differ between two frames by more than `tolerance` in any channel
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

fn at(x: f32, y: f32, z: f32, scale: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, y, z), Quaternion::identity(), Vector3::new(scale, scale, 1.0))
}

fn point_light(position: Vector3, cast_shadows: bool) -> DrawCallLight {
    DrawCallLight {
        light_type: LightType::Point,
        position: [position.x, position.y, position.z],
        color: [1.0, 1.0, 1.0],
        intensity: 2.0,
        radius: 6.0,
        cast_shadows,
        ..Default::default()
    }
}

#[test]
fn renderers_can_be_set_not_to_cast_shadows() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the renderer cast shadows test is skipped");
        return;
    };
    stand_up_services(device, queue);

    // ---------- the sun: a wall that does not cast, lit from the upper left, with two quads in front of it ----------
    let mut scene = Scene::new(device, queue);
    scene.ledgers[0].write::<SysRecordSun>(|sun| {
        sun.cast_shadows = true;
        sun.direction = Vector3::new(0.5, 0.0, 1.0);
        sun.color = Color::white();
    });
    scene.spawn(at(0.0, 0.0, 8.0, 30.0), RendererStatic::builder().cast_shadows(false).build());
    let left = scene.spawn(at(-1.5, 0.0, 4.0, 1.0), RendererStatic::builder().cast_shadows(false).build());
    let right = scene.spawn(at(1.5, 0.0, 4.0, 1.0), RendererStatic::builder().cast_shadows(false).build());

    let none = scene.frame(&[]);
    assert_eq!(scene.sun_record().0, 3, "renderers that do not cast should still be drawn");
    assert_eq!(scene.sun_record().1, 0, "renderers that do not cast should add nothing to the sun map");

    // the default casts; switching it on while running redraws the map on the next frame
    left.edit_facet::<RendererStatic>(|r| r.cast_shadows = RendererStatic::default().cast_shadows);
    let only_left = scene.frame(&[]);
    assert_eq!(scene.sun_record(), (3, 1, true), "the left quad now casts, so the map should be redrawn with it alone");
    assert!(changed(&none, &only_left, 8) > 0, "the left quad threw no shadow on the wall, which does not cast but should still receive");
    scene.frame(&[]);
    assert!(!scene.sun_record().2, "nothing changed, so the sun map should be reused");

    right.edit_facet::<RendererStatic>(|r| r.apply("cast_shadows", "true"));
    let both = scene.frame(&[]);
    assert_eq!(scene.sun_record(), (3, 2, true), "the right quad now casts too");
    assert!(changed(&only_left, &both, 8) > 0, "the right quad threw no shadow");

    // switching it off again redraws the map without it
    right.edit_facet::<RendererStatic>(|r| r.apply("cast_shadows", "false"));
    let left_again = scene.frame(&[]);
    assert_eq!(scene.sun_record(), (3, 1, true), "the right quad stopped casting, so the map should be redrawn without it");
    assert_eq!(changed(&only_left, &left_again, 0), 0, "with the right quad off again the frame should match the left quad alone");

    // ---------- a point light: no sun, a lamp in front of a wall that does not cast, a quad between them ----------
    let mut scene = Scene::new(device, queue);
    scene.ledgers[0].write::<SysRecordSun>(|sun| {
        sun.cast_shadows = false;
        sun.color = Color::black();
    });
    let lamp = Vector3::new(-2.0, 0.0, 7.0);
    scene.spawn(at(0.0, 0.0, 10.0, 40.0), RendererStatic::builder().cast_shadows(false).build());
    let caster = scene.spawn(at(-2.0, 0.5, 8.5, 1.0), RendererStatic::builder().build());

    let unshadowed = scene.frame(&[point_light(lamp, false)]);
    let shadowed = scene.frame(&[point_light(lamp, true)]);
    assert_eq!(scene.lights_record(), (1, 1), "the lamp should get a shadow and draw it");
    assert!(changed(&unshadowed, &shadowed, 8) > 0, "the quad threw no shadow from the lamp onto the wall");
    scene.frame(&[point_light(lamp, true)]);
    assert_eq!(scene.lights_record(), (1, 0), "nothing changed, so the shadow should be reused");

    caster.edit_facet::<RendererStatic>(|r| r.cast_shadows = false);
    let off = scene.frame(&[point_light(lamp, true)]);
    assert_eq!(scene.lights_record(), (1, 1), "the quad stopped casting, so the shadow should be redrawn");
    assert!(changed(&unshadowed, &off, 2) == 0, "with nothing casting the lamp should light the room as without shadows");
    scene.frame(&[point_light(lamp, true)]);
    assert_eq!(scene.lights_record(), (1, 0), "nothing changed, so the shadow should be reused");

    caster.edit_facet::<RendererStatic>(|r| r.cast_shadows = true);
    let on_again = scene.frame(&[point_light(lamp, true)]);
    assert_eq!(scene.lights_record(), (1, 1), "the quad casts again, so the shadow should be redrawn");
    assert_eq!(changed(&shadowed, &on_again, 0), 0, "casting again should throw the same shadow as before");
}
