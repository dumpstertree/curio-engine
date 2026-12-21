//! The sun's shadow maps (f-8hc4) on a real device (lavapipe is enough): each map is fitted to its seat's camera,
//! casters sharing a mesh are drawn in one instanced draw, seats with the same light and casters share a map, and a map
//! whose light and casters are unchanged is reused without being drawn again.

use camera::SysRecordCamera;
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
                label: Some("shadow volume test"),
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("shadow volume test") });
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

fn flat_at(position: Vector3, scale: f32) -> Matrix4x4 {
    Matrix4x4::new(position, Quaternion::from_angle_axis(Vector3::new(1.0, 0.0, 0.0), std::f32::consts::FRAC_PI_2), Vector3::new(scale, scale, 1.0))
}

fn upright_at(position: Vector3, scale: f32) -> Matrix4x4 {
    Matrix4x4::new(position, Quaternion::identity(), Vector3::new(scale, scale, 1.0))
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

struct Scene {
    graphics: Box<SystemComponentDefaultGraphics>,
    ledgers: Vec<Ledger>,
    device: &'static Device,
    queue: &'static Queue,
    mesh: Arc<Mesh>,
    lit: Arc<Material>,
}
impl Scene {
    fn new(device: &'static Device, queue: &'static Queue, seats: usize) -> Scene {
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers: Vec<Ledger> = (0..seats).map(|_| Ledger::new(network.clone())).collect();
        let mut graphics = SystemComponentDefaultGraphics::new();
        let width = 1.0 / seats as f32;
        let formation = Formation::custom(
            (0..seats)
                .map(|i| Seat::new(GraphicsMapping::new(Vector2::new(i as f32 * width, 0.0), Vector2::new((i + 1) as f32 * width, 1.0)), Vec::new(), NetworkModes::LocalHost))
                .collect(),
        );
        graphics.set_formation(&mut ledgers, &formation);
        Scene {
            graphics,
            ledgers,
            device,
            queue,
            mesh: quad(),
            lit: white_material("shader_module_lit"),
        }
    }
    fn sun(&mut self, seat: usize, direction: Vector3, shadow_distance: f32) {
        self.ledgers[seat].write::<SysRecordSun>(|sun| {
            sun.cast_shadows = true;
            sun.direction = direction;
            sun.color = Color::white();
            sun.shadow_distance = shadow_distance;
        });
    }
    fn camera(&mut self, seat: usize, position: Vector3) {
        self.ledgers[seat].write::<SysRecordCamera>(|camera| camera.cameras.position = position);
    }
    // a draw call per matrix, each casting shadows when `casts` says so
    fn draw(&mut self, seat: usize, matrices: &[(Matrix4x4, bool)]) {
        let (mesh, lit) = (self.mesh.clone(), self.lit.clone());
        self.ledgers[seat].write::<SysRecordRendering>(|x| {
            for (matrix, casts) in matrices {
                x.draw_calls
                    .push(DrawCall::draw_mesh_single(mesh.clone(), lit.clone(), *matrix, Color::white(), *casts));
            }
        });
    }
    fn render(&mut self) -> Vec<u8> {
        render_and_read(&mut self.graphics, &mut self.ledgers, self.device, self.queue).expect("the shadow frame failed validation")
    }
    fn record(&self, seat: usize) -> (usize, bool, usize, usize, usize) {
        let x = self.ledgers[seat].read::<SysRecordRendering>();
        (x.shadow_map, x.shadow_map_drawn, x.shadow_batches, x.shadow_drawn_instances, x.shadow_culled_instances)
    }
}

// a wall `depth` in front of a camera at `eye`, with a caster 4 units before it; the sun shines along +z and a little to the side
fn wall_frame_at(scene: &mut Scene, eye: Vector3, depth: f32, caster: bool) -> Vec<u8> {
    scene.camera(0, eye);
    scene.draw(0, &[(upright_at(eye + Vector3::new(0.0, 0.0, depth), 30.0 + depth), false), (upright_at(eye + Vector3::new(-1.5, 0.0, depth - 4.0), 1.0), caster)]);
    scene.render()
}

fn wall_frame(scene: &mut Scene, eye: Vector3, caster: bool) -> Vec<u8> {
    wall_frame_at(scene, eye, 8.0, caster)
}

#[test]
fn shadow_maps_follow_the_camera_and_are_shared_and_reused() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the shadow volume test is skipped");
        return;
    };
    stand_up_services(device, queue);

    // the map follows the camera: far from the world origin, where the old fixed 40 by 40 box never reached
    let mut scene = Scene::new(device, queue, 1);
    scene.sun(0, Vector3::new(0.5, 0.0, 1.0), 0.0);
    let far_eye = Vector3::new(300.0, 0.0, -200.0);
    let none = wall_frame(&mut scene, far_eye, false);
    let shadowed = wall_frame(&mut scene, far_eye, true);
    assert!(!changed(&none, &shadowed).is_empty(), "a caster far from the origin threw no shadow");
    assert_ne!(scene.record(0).0, 0, "a seat with a sun that casts shadows should sample a shadow map");

    // the shadow distance bounds it: a wall 30 units away is shadowed within a 50 unit distance, but left lit past a 5 unit one
    scene.sun(0, Vector3::new(0.5, 0.0, 1.0), 50.0);
    let distant_none = wall_frame_at(&mut scene, far_eye, 30.0, false);
    let distant = wall_frame_at(&mut scene, far_eye, 30.0, true);
    assert!(!changed(&distant_none, &distant).is_empty(), "a wall within the shadow distance was not shadowed");
    scene.sun(0, Vector3::new(0.5, 0.0, 1.0), 5.0);
    let short_none = wall_frame_at(&mut scene, far_eye, 30.0, false);
    let short = wall_frame_at(&mut scene, far_eye, 30.0, true);
    assert_eq!(changed(&short_none, &short), Vec::<usize>::new(), "a wall past the shadow distance was shadowed");
    scene.sun(0, Vector3::new(0.5, 0.0, 1.0), 0.0);

    // reused: the same sun, camera and casters again draw nothing and give the same frame
    let shadowed = wall_frame(&mut scene, far_eye, true);
    assert!(scene.record(0).1, "a changed shadow distance did not redraw the shadow map");
    let again = wall_frame(&mut scene, far_eye, true);
    let (map, drawn_this_frame, _, drawn, _) = scene.record(0);
    assert!(!drawn_this_frame, "an unchanged shadow map was drawn again");
    assert_eq!(drawn, 1, "a reused map should still report the casters it holds");
    assert_eq!(changed(&shadowed, &again), Vec::<usize>::new(), "the reused shadow map changed the frame");
    // a caster that moves, or a camera that moves, draws it again
    scene.camera(0, far_eye);
    scene.draw(0, &[(upright_at(far_eye + Vector3::new(0.0, 0.0, 8.0), 30.0), false), (upright_at(far_eye + Vector3::new(-1.0, 0.0, 4.0), 1.0), true)]);
    let moved = scene.render();
    assert!(scene.record(0).1, "a moved caster did not redraw the shadow map");
    assert!(!changed(&again, &moved).is_empty(), "the moved caster's shadow did not move");
    wall_frame(&mut scene, far_eye + Vector3::new(20.0, 0.0, 0.0), true);
    assert!(scene.record(0).1, "a moved camera did not redraw the shadow map");
    assert_eq!(scene.record(0).0, map, "the seat should keep drawing into its own map");

    // a sun pointing straight down (b-v6xg) shadows a floor below a flat caster
    let floor = (flat_at(Vector3::new(0.0, -2.0, 10.0), 30.0), false);
    scene.sun(0, Vector3::new(0.0, -1.0, 0.0), 0.0);
    scene.camera(0, Vector3::zero());
    scene.draw(0, &[floor]);
    let floor_none = scene.render();
    scene.draw(0, &[floor, (flat_at(Vector3::new(0.0, 0.0, 6.0), 2.0), true)]);
    let floor_shadowed = scene.render();
    assert!(!changed(&floor_none, &floor_shadowed).is_empty(), "a straight-down sun threw no shadow");
    // no direction at all casts no shadows instead of panicking
    scene.sun(0, Vector3::zero(), 0.0);
    scene.draw(0, &[floor, (flat_at(Vector3::new(0.0, 0.0, 6.0), 2.0), true)]);
    scene.render();
    assert_eq!(scene.record(0).0, 0, "a sun with no direction should leave the seat without a shadow map");

    // batched: three draw calls of one mesh are one instanced draw, and a second mesh adds one more
    scene.sun(0, Vector3::new(0.5, -0.5, 1.0), 0.0);
    scene.draw(0, &[(upright_at(Vector3::new(-1.0, 0.0, 4.0), 1.0), true), (upright_at(Vector3::new(0.0, 0.0, 4.0), 1.0), true), (upright_at(Vector3::new(1.0, 0.0, 4.0), 1.0), true)]);
    scene.render();
    let (_, _, batches, drawn, _) = scene.record(0);
    assert_eq!((batches, drawn), (1, 3), "casters sharing a mesh should be one instanced draw");
    let other_mesh = quad();
    scene.draw(0, &[(upright_at(Vector3::new(-1.0, 0.0, 4.0), 1.0), true), (upright_at(Vector3::new(1.0, 0.0, 4.0), 1.0), true)]);
    let lit = scene.lit.clone();
    scene.ledgers[0].write::<SysRecordRendering>(|x| {
        x.draw_calls
            .push(DrawCall::draw_mesh_single(other_mesh.clone(), lit.clone(), upright_at(Vector3::new(0.0, 0.0, 4.0), 1.0), Color::white(), true))
    });
    scene.render();
    assert_eq!(scene.record(0).2, 2, "two meshes should be two instanced draws");

    // shared: two seats with the same sun, camera and casters sample one map drawn once
    let mut split = Scene::new(device, queue, 2);
    let casters = [(upright_at(Vector3::new(0.0, 0.0, 8.0), 30.0), false), (upright_at(Vector3::new(-1.5, 0.0, 4.0), 1.0), true)];
    for seat in 0..2 {
        split.sun(seat, Vector3::new(0.5, 0.0, 1.0), 0.0);
        split.draw(seat, &casters);
    }
    let shared = split.render();
    let (left, right) = (split.record(0), split.record(1));
    assert_ne!(left.0, 0, "the seats should have a shadow map");
    assert_eq!(left.0, right.0, "seats with the same sun, camera and casters should share one shadow map");
    // both halves show the shadow: each seat's half differs from a frame without the caster in the same place
    for seat in 0..2 {
        split.draw(seat, &casters[..1]);
    }
    let unshadowed = split.render();
    let (width, _) = SIZE;
    let halves: Vec<bool> = changed(&unshadowed, &shared)
        .into_iter()
        .map(|i| (i as u32 % width) < width / 2)
        .collect();
    assert!(halves.contains(&true) && halves.contains(&false), "the shared shadow map should shadow both seats");
    // a seat whose camera moves gets its own map; one whose sun stops casting gets none
    for seat in 0..2 {
        split.draw(seat, &casters);
    }
    split.camera(1, Vector3::new(40.0, 0.0, 0.0));
    split.render();
    assert_ne!(split.record(0).0, split.record(1).0, "seats with different cameras should not share a shadow map");
    split.ledgers[1].write::<SysRecordSun>(|sun| sun.cast_shadows = false);
    split.render();
    assert_eq!(split.record(1).0, 0, "a seat whose sun casts no shadows should sample no shadow map");
    assert_ne!(split.record(0).0, 0);
}
