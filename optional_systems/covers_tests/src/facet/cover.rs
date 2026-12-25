#[cfg(test)]
mod tests {
    use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, Matrix4x4, Nerve, NetworkModes, PluginCommon, Quaternion, Seat, Services, Severity, Vector2, Vector3};
    use egui_wgpu::wgpu::{
        Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, Origin3d, PowerPreference, Queue, RequestAdapterOptions, TexelCopyBufferInfo, TexelCopyBufferLayout,
        TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    };
    use ext_rendering::SysRecordRendering;
    use gameplay::built_in::facet::transform::transform3d::Transform3D;
    use gameplay::context_3d::Context3D;
    use gameplay::static_data::global_ecs::get_global_ecs_instances;

    use covers::{Cover, CoverAsset};
    use covers_core::{Ground, STARTING_POINTS};
    use curio_core::Color;
    use gameplay::traits::field_override::FieldOverride;
    use lighting::SysRecordSun;
    use placement::{Space, SpaceAsset};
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
                    label: Some("cover facet test"),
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
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("cover facet test") });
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

    fn at(x: f32, z: f32) -> Matrix4x4 {
        Matrix4x4::new(Vector3::new(x, -1.6, z), Quaternion::identity(), Vector3::one())
    }

    fn meadow() -> Arc<CoverAsset> {
        Arc::new(CoverAsset::from_bits(&STARTING_POINTS[1].1.as_bytes().to_vec()))
    }

    // one test, as the engine's services are one for the whole program
    #[test]
    fn the_cover_facet_draws_a_cover_in_a_game() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the cover facet test is skipped");
            return;
        };
        stand_up_services(device, queue);
        let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
        let mut ledgers = vec![Ledger::new(network.clone())];
        let mut graphics = SystemComponentDefaultGraphics::new();
        let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
        graphics.set_formation(&mut ledgers, &formation);
        ledgers[0].write::<camera::SysRecordCamera>(|c| {
            c.cameras.position = Vector3::zero();
            c.cameras.rotation = Quaternion::from_look_rotation(Vector3::forward(), Vector3::up());
        });
        ledgers[0].write::<SysRecordSun>(|sun| {
            sun.cast_shadows = true;
            sun.direction = Vector3::new(0.3, -1.0, 0.5);
        });
        let mut habit = get_global_ecs_instances()
            .into_iter()
            .find(|h| h.name() == "covers::habit::draw_covers::Instance")
            .expect("the cover habit is not registered");
        let mut context = Context3D::new(std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new())));
        let mut nerve = Nerve::new(network);
        let form = context
            .spawner("field")
            .facet(Transform3D::default())
            .facet(Cover::new(meadow()))
            .spawn();
        form.edit_facet::<Transform3D>(|t| t.ws_matrix = at(0.0, 7.0));
        let triangles = |ledger: &Ledger| -> usize {
            ledger
                .read::<SysRecordRendering>()
                .draw_calls
                .iter()
                .map(|x| x.mesh.indicies.len() / 3)
                .sum()
        };

        let empty = render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap();
        habit.did_tick(&mut ledgers[0], &mut context, &mut nerve);
        let near = triangles(&ledgers[0]);
        let frame = render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap_or_else(|e| panic!("the frame failed validation: {e}"));
        let changed = frame
            .chunks(4)
            .zip(empty.chunks(4))
            .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8))
            .count();
        assert!(changed > 1500, "no cover was drawn: {changed}");

        // far off only the ground's colour is left of the same field
        form.edit_facet::<Transform3D>(|t| t.ws_matrix = at(0.0, 70.0));
        habit.did_tick(&mut ledgers[0], &mut context, &mut nerve);
        let calls = ledgers[0].read::<SysRecordRendering>().draw_calls.clone();
        assert_eq!(calls.len(), 1, "the stain alone");
        assert!(triangles(&ledgers[0]) < near / 20);
        render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap();

        it_costs_by_what_is_near();
        its_fields_are_set_by_name();
        a_placement_and_what_it_names_are_loaded();
    }

    fn it_costs_by_what_is_near() {
        let mut cover = Cover::new(meadow());
        cover.stain = 0.0;
        cover.seed = 3;
        let world = Matrix4x4::default();
        // the same place on a small floor and on one a hundred times as large
        cover.set_ground(Ground::patch(120.0, 120.0));
        let small = cover.draw_calls(&world, [0.0, 1.7, 0.0]).len();
        cover.set_ground(Ground::patch(1000.0, 1000.0));
        let calls = cover.draw_calls(&world, [0.0, 1.7, 0.0]);
        assert_eq!(calls.len(), small);
        // each tile that was drawn is kept, and only what comes near is built
        let again = cover.draw_calls(&world, [0.0, 1.7, 0.0]);
        assert!(
            calls
                .iter()
                .zip(&again)
                .all(|(a, b)| Arc::ptr_eq(&a.mesh, &b.mesh))
        );
        assert!(cover.at(1.0, 1.0).height > 0.1);
        // a cover that is turned and twice as large is still seen from where the eye is
        let turned = Matrix4x4::new(Vector3::new(50.0, 0.0, 0.0), Quaternion::from_look_rotation(Vector3::new(1.0, 0.0, 0.0), Vector3::up()), Vector3::new(2.0, 2.0, 2.0));
        let calls = cover.draw_calls(&turned, [50.0, 1.7, 30.0]);
        let nearest = calls
            .iter()
            .map(|x| x.matrix[0].model[3])
            .map(|p| (p[0] - 50.0).hypot(p[2] - 30.0))
            .fold(f32::MAX, f32::min);
        assert!(nearest < 12.0, "{nearest}");
    }

    fn its_fields_are_set_by_name() {
        let mut cover = Cover::new(meadow());
        for (field, value) in [("seed", "12"), ("width", "4"), ("depth", "6"), ("lines", "270"), ("cast_shadows", "true"), ("stain", "0"), ("nonsense", "x")] {
            cover.apply(field, value);
        }
        let calls = cover.draw_calls(&at(0.0, 9.0), [0.0; 3]);
        assert!(!calls.is_empty() && calls.iter().all(|x| x.cast_shadow));
        let model = cover.model(&at(0.0, 9.0)).unwrap();
        let (lo, hi) = model.cover.bounds().unwrap();
        assert_eq!((lo, hi), ([-2.0, -3.0], [2.0, 3.0]));
        // it stays the same one when it moves, with or without a seed of its own
        assert_eq!(cover.seed_at(&at(0.0, 9.0)), cover.seed_at(&at(5.0, 9.0)));
        let mut own = Cover::new(meadow());
        own.model(&at(0.0, 9.0));
        assert_eq!(own.seed_at(&at(0.0, 9.0)), own.seed_at(&at(5.0, 9.0)));
        // a space in place of the patch, and another one when that changes
        cover.space = Some(Arc::new(SpaceAsset::new(Space::new(30, 10, 1.0))));
        assert_eq!(
            cover
                .model(&at(0.0, 9.0))
                .unwrap()
                .cover
                .bounds()
                .unwrap()
                .1,
            [30.0, 10.0]
        );
        cover.ground = Color::new_0255(90, 70, 50, 255);
        cover.stain = 2.0;
        assert_eq!(cover.draw_calls(&at(0.0, 60.0), [0.0; 3]).len(), 1);
    }

    fn a_placement_and_what_it_names_are_loaded() {
        use curio_core::{AssetDatabaseListing, Assets};
        let placement = b"maps: [{ id: sunny, type: tag, values: { sun: 1 } }]".to_vec();
        Assets::append_listing("floor.placement".to_string(), 91, AssetDatabaseListing::Embedded(placement));
        let text = "placement: floor.placement\nlayers: [{ id: a, element: strand, density: 50, needs: { sunny: [0.5, 1] } }]";
        let asset = CoverAsset::from_bits(&text.as_bytes().to_vec());
        let mut space = Space::new(20, 20, 1.0);
        space.tag_where("sun", |x| x[0] < 10.0);
        let grown = asset.grow(&Ground::new(space), &Default::default());
        assert!(grown.fixes.is_empty(), "{:?}", grown.fixes);
        assert!(grown.at(5.0, 10.0).density > 45.0 && grown.at(15.0, 10.0).density == 0.0);
        let missing = CoverAsset::from_bits(&text.replace("floor.", "other.").as_bytes().to_vec()).grow(&Ground::patch(4.0, 4.0), &Default::default());
        assert!(
            missing
                .fixes
                .iter()
                .any(|x| x.to_string().contains("there is no `other.placement`"))
        );
    }
}
