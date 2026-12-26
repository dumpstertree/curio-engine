//! The vegetation shader on a real device (lavapipe is enough): light through a leaf, its two faces, its wind (f-nfsv).
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{
    ASSET_UID_SHADER_LIT, ASSET_UID_SHADER_VEGETATION, AssetCache, AssetDatabase, AssetPipeline, Assets, Color, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, TextureAsset, Vector2,
    Vector3,
};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use ext_rendering::{DrawCall, Material, Mesh, SysRecordRendering, SysRecordWind, VegetationSettings, VegetationVertex, data::material::ShaderDesc};
use lighting::{DrawCallLight, LightType, SysRecordAmbient, SysRecordLights, SysRecordSun};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;
use std::sync::Arc;
use time::SysRecordTime;

const SIZE: (u32, u32) = (128, 128);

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
                label: Some("vegetation test"),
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
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("vegetation test") });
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

fn material(shader: i16, settings: &[VegetationSettings]) -> Arc<Material> {
    let mut material = Material::new("vegetation test", Assets::load_asset::<ShaderDesc>(&shader), false);
    material.set_texture_with_label(Some(Arc::new(TextureAsset::new_from_buffer(Some("white"), 1, 1, &[255; 4]))), "diffuse");
    material.set_vegetation(settings);
    material.finalize();
    Arc::new(material)
}

fn leaf(settings: VegetationSettings) -> Arc<Material> {
    material(ASSET_UID_SHADER_VEGETATION, &[settings])
}

// one sheet in the xy plane from `lo` to `hi`, its front to -z, leaning by `lean` at its top
fn sheet(lo: [f32; 2], hi: [f32; 2], lean: f32) -> Arc<Mesh> {
    let corners = [[lo[0], lo[1]], [lo[0], hi[1]], [hi[0], hi[1]], [hi[0], lo[1]]];
    let vertices = corners
        .iter()
        .map(|p| {
            VegetationVertex {
                position: [p[0], p[1], 0.0],
                normal: [0.0, 0.0, -1.0],
                uv: [0.5; 2],
                root: [(lo[0] + hi[0]) * 0.5, lo[1], 0.0],
                lean: if p[1] == hi[1] { lean } else { 0.0 },
                ..Default::default()
            }
            .vertex()
        })
        .collect();
    Arc::new(Mesh::new("sheet".to_string(), vertices, vec![0, 1, 2, 0, 2, 3], Matrix4x4::default()))
}

fn at(x: f32, z: f32) -> Matrix4x4 {
    Matrix4x4::new(Vector3::new(x, 0.0, z), Quaternion::identity(), Vector3::one())
}

struct Scene {
    graphics: Box<SystemComponentDefaultGraphics>,
    ledgers: Vec<Ledger>,
    device: &'static Device,
    queue: &'static Queue,
}
impl Scene {
    fn new(device: &'static Device, queue: &'static Queue) -> Scene {
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers = vec![Ledger::new(network)];
        let mut graphics = SystemComponentDefaultGraphics::new();
        let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
        graphics.set_formation(&mut ledgers, &formation);
        let mut scene = Scene { graphics, ledgers, device, queue };
        scene.look(Vector3::zero());
        scene.light([0.0, 0.0, 1.0], 0.0, 0.0);
        scene.wind(0.0);
        // so what is drawn stands out from what is not, however dark it is
        scene.ledgers[0].write::<skybox::SysRecordSkybox>(|x| x.skybox = skybox::SkyboxTypes::Color(Color::new_01(0.0, 0.0, 1.0, 1.0)));
        scene
    }

    fn look(&mut self, position: Vector3) {
        self.ledgers[0].write::<camera::SysRecordCamera>(|c| {
            c.cameras.position = position;
            c.cameras.rotation = Quaternion::from_look_rotation(Vector3::forward(), Vector3::up());
        });
    }

    fn light(&mut self, direction: [f32; 3], sun: f32, ambient: f32) {
        self.ledgers[0].write::<SysRecordSun>(|x| {
            x.cast_shadows = true;
            x.direction = Vector3::new(direction[0], direction[1], direction[2]);
            x.color = Color::new_01(sun, sun, sun, 1.0);
        });
        self.ledgers[0].write::<SysRecordAmbient>(|x| x.settings.strength = ambient);
    }

    fn wind(&mut self, strength: f32) {
        self.ledgers[0].write::<SysRecordWind>(|x| x.settings.strength = strength);
    }

    fn wait(&mut self, seconds: f64) {
        self.ledgers[0].write::<SysRecordTime>(|x| x.scaled_time += seconds);
    }

    fn frame(&mut self, calls: &[DrawCall], lights: &[DrawCallLight]) -> Vec<u8> {
        self.ledgers[0].write::<SysRecordRendering>(|x| x.draw_calls = calls.to_vec());
        self.ledgers[0].write::<SysRecordLights>(|x| x.all_lights = lights.to_vec());
        render_and_read(&mut self.graphics, &mut self.ledgers, self.device, self.queue).unwrap_or_else(|e| panic!("the frame failed validation: {e}"))
    }

    // red at the middle of a frame of one sheet, two metres off
    fn middle(&mut self, material: &Arc<Material>, turned: bool, lights: &[DrawCallLight], more: &[DrawCall]) -> u8 {
        let facing = if turned { Vector3::back() } else { Vector3::forward() };
        let matrix = Matrix4x4::new(Vector3::new(0.0, 0.0, 2.0), Quaternion::from_look_rotation(facing, Vector3::up()), Vector3::one());
        let mut calls = vec![DrawCall::draw_mesh_single(sheet([-1.0; 2], [1.0; 2], 0.0), material.clone(), matrix, Color::white(), false)];
        calls.extend(more.iter().cloned());
        pixel(&self.frame(&calls, lights), SIZE.0 / 2, SIZE.1 / 2)[0]
    }
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * SIZE.0 + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

// pixels that are not the sky's
fn drawn(pixels: &[u8]) -> Vec<bool> {
    pixels
        .chunks(4)
        .map(|p| !(p[2] > 200 && p[0] < 60))
        .collect()
}

fn count(pixels: &[u8]) -> usize {
    drawn(pixels).iter().filter(|x| **x).count()
}

fn torch(z: f32) -> DrawCallLight {
    DrawCallLight {
        light_type: LightType::Point,
        position: [0.0, 0.0, z],
        color: [0.5; 3],
        intensity: 1.0,
        radius: 8.0,
        cast_shadows: true,
        ..Default::default()
    }
}

#[test]
fn vegetation() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the vegetation test is skipped");
        return;
    };
    stand_up_services(device, queue);
    let mut scene = Scene::new(device, queue);
    it_is_black_without_light(&mut scene);
    plain_it_is_as_the_lit_shader_has_it(&mut scene);
    light_shines_through(&mut scene);
    both_faces_draw_from_one_set_of_triangles(&mut scene);
    a_soft_normal_is_not_turned_from_behind(&mut scene);
    deep_inside_it_is_darker_in_the_shade_alone(&mut scene);
    layers_have_their_own_settings(&mut scene);
    it_sways_and_its_shadows_do_not(&mut scene);
    what_is_nearer_than_shade_from_does_not_shade_it(&mut scene);
    a_leaf_with_shade_from_shades_the_ground_the_same(&mut scene);
    nothing_pops_at_the_edge(&mut scene);
    levels_fade_into_each_other(&mut scene);
}

fn it_is_black_without_light(scene: &mut Scene) {
    scene.light([0.0, 0.0, 1.0], 0.0, 0.0);
    let all = VegetationSettings {
        through: 1.0,
        wrap: 1.0,
        sheen: 1.0,
        variation: 1.0,
        ..Default::default()
    };
    assert_eq!(scene.middle(&leaf(all), false, &[], &[]), 0);
    assert_eq!(scene.middle(&leaf(all), true, &[], &[]), 0);
}

fn plain_it_is_as_the_lit_shader_has_it(scene: &mut Scene) {
    let (plain, lit) = (leaf(VegetationSettings::plain()), material(ASSET_UID_SHADER_LIT, &[]));
    // from far enough aside that the lit shader's highlight is not in the middle
    for (direction, sun) in [([1.2, 0.0, 1.0], 0.6), ([0.0, -1.5, 1.0], 0.9), ([0.0, 0.0, -1.0], 0.9)] {
        scene.light(direction, sun, 0.1);
        let (a, b) = (scene.middle(&plain, false, &[], &[]), scene.middle(&lit, false, &[], &[]));
        assert!(a.abs_diff(b) <= 2, "the sun from {direction:?}: {a} is not the lit shader's {b}");
    }
    scene.light([0.0, 0.0, 1.0], 0.0, 0.1);
    let lamp = DrawCallLight { position: [1.8, 0.0, 0.6], ..torch(0.0) };
    let (a, b) = (scene.middle(&plain, false, std::slice::from_ref(&lamp), &[]), scene.middle(&lit, false, &[lamp], &[]));
    assert!(a > 100 && a.abs_diff(b) <= 3, "by a lamp {a} is not the lit shader's {b}");
}

fn light_shines_through(scene: &mut Scene) {
    let (thin, thick) = (leaf(VegetationSettings::default()), leaf(VegetationSettings { through: 0.0, ..Default::default() }));
    // a wall between the leaf and the light behind it
    let wall = |z: f32| DrawCall::draw_mesh_single(sheet([-3.0; 2], [3.0; 2], 0.0), thick.clone(), at(0.0, z), Color::white(), true);

    scene.light([0.0, 0.0, -1.0], 0.5, 0.02);
    let (through, dark) = (scene.middle(&thin, false, &[], &[]), scene.middle(&thick, false, &[], &[]));
    assert!(through > dark + 60, "against the sun a leaf is {through} and bark {dark}");
    let (through, dark) = (scene.middle(&thin, false, &[], &[wall(4.0)]), scene.middle(&thick, false, &[], &[wall(4.0)]));
    assert!(through.abs_diff(dark) <= 1, "in full shade a leaf glows: {through} for {dark}");

    scene.light([0.0, 0.0, 1.0], 0.0, 0.02);
    let (through, dark) = (scene.middle(&thin, false, &[torch(4.0)], &[]), scene.middle(&thick, false, &[torch(4.0)], &[]));
    assert!(through > dark + 60, "before a torch a leaf is {through} and bark {dark}");
    let (through, dark) = (scene.middle(&thin, false, &[torch(4.0)], &[wall(3.0)]), scene.middle(&thick, false, &[torch(4.0)], &[wall(3.0)]));
    assert!(through.abs_diff(dark) <= 1, "in a torch's shade a leaf glows: {through} for {dark}");

    // a leaf that casts a shadow does not stand in its own
    let own = |scene: &mut Scene, cast: bool| {
        let call = DrawCall::draw_mesh_single(sheet([-1.0; 2], [1.0; 2], 0.0), thin.clone(), at(0.0, 2.0), Color::white(), cast);
        pixel(&scene.frame(&[call], &[torch(4.0)]), SIZE.0 / 2, SIZE.1 / 2)[0]
    };
    let (with, without) = (own(scene, true), own(scene, false));
    assert!(with.abs_diff(without) <= 1, "a leaf shades itself: {with} for {without}");
}

fn both_faces_draw_from_one_set_of_triangles(scene: &mut Scene) {
    scene.light([0.0, 0.0, 1.0], 0.6, 0.1);
    let plain = VegetationSettings::plain();
    let (both, one) = (leaf(plain), leaf(VegetationSettings { two_sided: false, ..plain }));
    let (front, back) = (scene.middle(&both, false, &[], &[]), scene.middle(&both, true, &[], &[]));
    assert!(front > 100 && front.abs_diff(back) <= 2, "its back is {back} where its front is {front}");
    let sheet = sheet([-1.0; 2], [1.0; 2], 0.0);
    let seen = |scene: &mut Scene, facing: Vector3| {
        let matrix = Matrix4x4::new(Vector3::new(0.0, 0.0, 2.0), Quaternion::from_look_rotation(facing, Vector3::up()), Vector3::one());
        count(&scene.frame(&[DrawCall::draw_mesh_single(sheet.clone(), one.clone(), matrix, Color::white(), false)], &[]))
    };
    assert!(seen(scene, Vector3::forward()) > 1000);
    assert_eq!(seen(scene, Vector3::back()), 0, "one side alone shows from behind");
}

fn a_soft_normal_is_not_turned_from_behind(scene: &mut Scene) {
    // from behind, lit from behind it too: a leaf's own normal turns to the viewer and out of the light, a crown's does not
    scene.light([0.0, 0.0, -1.0], 0.6, 0.02);
    let own = VegetationSettings::plain();
    let soft = VegetationSettings { soft_normals: 0.9, ..own };
    let (own, soft) = (scene.middle(&leaf(own), true, &[], &[]), scene.middle(&leaf(soft), true, &[], &[]));
    assert!(own < 60 && soft > 150, "{own} and {soft}");
}

fn deep_inside_it_is_darker_in_the_shade_alone(scene: &mut Scene) {
    let deep = {
        let mut vertices = sheet([-1.0; 2], [1.0; 2], 0.0).verticies.clone();
        for v in &mut vertices {
            *v = VegetationVertex { inner: 1.0, ..VegetationVertex::read(v) }.vertex();
        }
        Arc::new(Mesh::new("deep".to_string(), vertices, vec![0, 1, 2, 0, 2, 3], Matrix4x4::default()))
    };
    let mut look = |sun: f32, ambient: f32, inner_dark: f32| {
        scene.light([0.0, 0.0, 1.0], sun, ambient);
        let material = leaf(VegetationSettings { inner_dark, ..VegetationSettings::plain() });
        let call = DrawCall::draw_mesh_single(deep.clone(), material, at(0.0, 2.0), Color::white(), false);
        pixel(&scene.frame(&[call], &[]), SIZE.0 / 2, SIZE.1 / 2)[0]
    };
    assert!(look(0.0, 0.5, 1.0) == 0 && look(0.0, 0.5, 0.0) > 150);
    assert_eq!(look(0.6, 0.0, 1.0), look(0.6, 0.0, 0.0));
}

fn layers_have_their_own_settings(scene: &mut Scene) {
    scene.light([0.0, 0.0, -1.0], 0.5, 0.0);
    let two = material(ASSET_UID_SHADER_VEGETATION, &[VegetationSettings::plain(), VegetationSettings { through: 1.0, ..VegetationSettings::plain() }]);
    let mut vertices = vec![];
    let mut indices = vec![];
    for (layer, lo) in [(0u8, [-1.0, -1.0]), (1, [0.0, -1.0])] {
        let half = sheet(lo, [lo[0] + 1.0, 1.0], 0.0);
        indices.extend(half.indicies.iter().map(|i| i + vertices.len() as u32));
        vertices.extend(
            half.verticies
                .iter()
                .map(|v| VegetationVertex { layer, ..VegetationVertex::read(v) }.vertex()),
        );
    }
    let mesh = Arc::new(Mesh::new("two".to_string(), vertices, indices, Matrix4x4::default()));
    let frame = scene.frame(&[DrawCall::draw_mesh_single(mesh, two, at(0.0, 2.0), Color::white(), false)], &[]);
    let sides = [SIZE.0 / 4 + 12, SIZE.0 * 3 / 4 - 12].map(|x| pixel(&frame, x, SIZE.1 / 2)[0]);
    assert!(sides.iter().min() == Some(&0) && *sides.iter().max().unwrap() > 100, "{sides:?}");
}

fn it_sways_and_its_shadows_do_not(scene: &mut Scene) {
    scene.light([0.3, -1.0, 1.0], 0.6, 0.2);
    scene.look(Vector3::zero());
    let settings = VegetationSettings { stiffness: 0.0, ..Default::default() };
    let sways = leaf(settings);
    let blade = |lean: f32, material: &Arc<Material>| DrawCall::draw_mesh_single(sheet([-0.2, -0.8], [0.2, 0.8], lean), material.clone(), at(0.0, 2.0), Color::white(), true);
    let lamp = [DrawCallLight { position: [1.0, 1.0, 1.0], ..torch(0.0) }];

    // strength 0 is exactly the mesh as it is
    let still = scene.frame(&[blade(1.0, &leaf(VegetationSettings { wind: 0.0, ..settings }))], &lamp);
    let call = [blade(1.0, &sways)];
    scene.wait(0.4);
    assert!(scene.frame(&call, &lamp) == still, "it moves in still air");

    // in a wind it moves from frame to frame, and the maps of its shadow are kept
    scene.wind(1.0);
    let first = scene.frame(&call, &lamp);
    scene.wait(0.4);
    let second = scene.frame(&call, &lamp);
    assert!(first != still && second != first, "it does not move in the wind");
    let record = scene.ledgers[0].read::<SysRecordRendering>();
    assert!(record.shadow_map > 0 && !record.shadow_map_drawn, "the sun's shadow map was drawn again");
    let lights = scene.ledgers[0].read::<SysRecordLights>();
    assert_eq!((lights.shadowed_lights, lights.shadow_lights_drawn), (1, 0), "the lamp's shadow was drawn again");
    // its foot stays where it is
    let foot = |pixels: &[u8]| {
        let rows: Vec<Vec<bool>> = drawn(pixels)
            .chunks(SIZE.0 as usize)
            .map(|x| x.to_vec())
            .collect();
        rows.iter().rposition(|x| x.contains(&true))
    };
    assert_eq!(foot(&second), foot(&still));

    // what has no weight does not move
    let unweighted = [blade(0.0, &sways)];
    let windy = scene.frame(&unweighted, &lamp);
    scene.wind(0.0);
    assert!(scene.frame(&unweighted, &lamp) == windy, "what has no weight moves");
}

fn what_is_nearer_than_shade_from_does_not_shade_it(scene: &mut Scene) {
    let reach = |shade_from: f32| leaf(VegetationSettings { shade_from, ..VegetationSettings::plain() });
    let bark = reach(0.0);
    // the leaf is at z 2 and the light behind the viewer
    let wall = |z: f32| DrawCall::draw_mesh_single(sheet([-3.0; 2], [3.0; 2], 0.0), bark.clone(), at(0.0, z), Color::white(), true);
    let mut check = |scene: &mut Scene, lights: &[DrawCallLight], z: f32, cases: &[(f32, bool)]| {
        for (shade_from, lit) in cases {
            let material = reach(*shade_from);
            let (open, behind) = (scene.middle(&material, false, lights, &[]), scene.middle(&material, false, lights, &[wall(z)]));
            assert!(open > 60, "{open} in the open");
            assert!(if *lit { open.abs_diff(behind) <= 1 } else { behind + 30 < open }, "with shade_from {shade_from} and a wall at {z}: {behind}, and {open} in the open");
        }
    };
    scene.light([0.0, 0.0, 1.0], 0.6, 0.02);
    check(scene, &[], -1.0, &[(0.0, false), (2.5, false), (3.2, true), (20.0, true)]);
    scene.light([0.0, 0.0, 1.0], 0.0, 0.02);
    check(scene, &[torch(-2.0)], -1.0, &[(0.0, false), (2.7, false), (3.3, true), (20.0, true)]);
    // what stands right at the lamp shades it however far that is
    check(scene, &[torch(-2.0)], -1.8, &[(20.0, false)]);
}

fn a_leaf_with_shade_from_shades_the_ground_the_same(scene: &mut Scene) {
    scene.light([0.0, 0.0, 1.0], 0.6, 0.1);
    // a small leaf over a sheet that fills the frame, its shadow from the lamp beside it and from the sun behind it
    let ground = DrawCall::draw_mesh_single(sheet([-4.0; 2], [4.0; 2], 0.0), material(ASSET_UID_SHADER_LIT, &[]), at(0.0, 3.0), Color::white(), false);
    let lamp = [DrawCallLight { position: [1.0, 0.0, 0.5], ..torch(0.0) }];
    let mut look = |shade_from: f32, cast: bool| {
        let material = leaf(VegetationSettings { shade_from, ..VegetationSettings::plain() });
        let call = DrawCall::draw_mesh_single(sheet([-0.3; 2], [0.3; 2], 0.0), material, at(0.0, 2.0), Color::white(), cast);
        scene.frame(&[ground.clone(), call], &lamp)
    };
    let (without, with, none) = (look(0.0, true), look(6.0, true), look(0.0, false));
    assert!(without == with, "its shadow is another");
    let differ = without
        .chunks(4)
        .zip(none.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert!(differ > 100, "it has no shadow: {differ}");
}

fn nothing_pops_at_the_edge(scene: &mut Scene) {
    scene.light([0.0, 0.0, 1.0], 0.6, 0.5);
    let blade = sheet([-0.05, -1.0], [0.05, 1.0], 1.0);
    let material = leaf(VegetationSettings { stiffness: 0.0, wind: 2.0, ..Default::default() });
    // each way in turn, one of which is into the frame
    let mut came_in = 0;
    for direction in [90.0, 270.0] {
        scene.ledgers[0].write::<SysRecordWind>(|x| {
            x.settings.strength = 1.0;
            x.settings.gust_strength = 0.0;
            x.settings.direction = direction;
        });
        for step in 0..40 {
            let call = DrawCall::draw_mesh_single(blade.clone(), material.clone(), at(1.0 + step as f32 * 0.05, 2.0), Color::white(), false);
            let seen = count(&scene.frame(&[call], &[]));
            let record = scene.ledgers[0].read::<SysRecordRendering>();
            let at_rest = 1.0 + step as f32 * 0.05 - 0.05 > 2.0 * 30.0f32.to_radians().tan();
            came_in += (at_rest && seen > 0) as usize;
            assert!(seen == 0 || record.drawn_instances == 1);
        }
        // far off to the side it is left out all the same
        scene.frame(&[DrawCall::draw_mesh_single(blade.clone(), material.clone(), at(8.0, 2.0), Color::white(), false)], &[]);
        assert_eq!(
            scene.ledgers[0]
                .read::<SysRecordRendering>()
                .culled_instances,
            1
        );
    }
    assert!(came_in > 3, "nothing leaned into the frame from outside it: {came_in}");
    scene.ledgers[0].write::<SysRecordWind>(|x| x.settings = Default::default());
    scene.wind(0.0);
}

fn levels_fade_into_each_other(scene: &mut Scene) {
    scene.light([0.0, 0.0, 1.0], 0.6, 0.5);
    let material = leaf(VegetationSettings::default());
    let whole = DrawCall::draw_mesh_single(sheet([-1.0; 2], [1.0; 2], 0.0), material, at(0.0, 2.0), Color::white(), false);
    let mut shown = |fade: f32| drawn(&scene.frame(&[whole.clone().faded(fade)], &[]));
    let full = shown(1.0);
    let all = full.iter().filter(|x| **x).count();
    for share in [0.25, 0.5, 0.8] {
        let (coming, going) = (shown(-share), shown(1.0 - share));
        // between them each pixel is drawn once
        assert!((0..full.len()).all(|i| (coming[i] as u8 + going[i] as u8) == full[i] as u8));
        let part = coming.iter().filter(|x| **x).count() as f32 / all as f32;
        assert!((part - share).abs() < 0.08, "{part} for {share}");
    }
}
