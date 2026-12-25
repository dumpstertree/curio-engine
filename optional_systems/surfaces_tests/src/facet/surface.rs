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

    use curio_core::Color;
    use gameplay::traits::field_override::FieldOverride;
    use lighting::SysRecordSun;
    use placement::{Space, SpaceAsset};
    use pollster::FutureExt;
    use rendering::SystemComponentDefaultGraphics;
    use std::sync::Arc;
    use surfaces::{Surface, SurfaceAsset};
    use surfaces_core::{Column, Place, STARTING_POINTS};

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
                    label: Some("surface facet test"),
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
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("surface facet test") });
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

    fn slabs() -> Arc<SurfaceAsset> {
        Arc::new(SurfaceAsset::from_bits(&STARTING_POINTS[0].1.as_bytes().to_vec()))
    }

    fn sized(width: f32, depth: f32) -> Surface {
        let mut surface = Surface::new(slabs());
        (surface.width, surface.depth) = (width, depth);
        surface
    }

    // one test, as the engine's services are one for the whole program
    #[test]
    fn the_surface_facet_draws_floors_and_walls_in_a_game() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the surface facet test is skipped");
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
            .find(|h| h.name() == "surfaces::habit::draw_surfaces::Instance")
            .expect("the surface habit is not registered");
        let mut context = Context3D::new(std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new())));
        let mut nerve = Nerve::new(network);
        let form = context
            .spawner("floor")
            .facet(Transform3D::default())
            .facet(sized(12.0, 12.0))
            .spawn();
        form.edit_facet::<Transform3D>(|t| t.ws_matrix = at(0.0, 7.0));

        let empty = render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap();
        habit.did_tick(&mut ledgers[0], &mut context, &mut nerve);
        assert_eq!(ledgers[0].read::<SysRecordRendering>().draw_calls.len(), 1);
        let frame = render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap_or_else(|e| panic!("the frame failed validation: {e}"));
        let changed = frame
            .chunks(4)
            .zip(empty.chunks(4))
            .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8))
            .count();
        assert!(changed > 1500, "no floor was drawn: {changed}");

        pieces_side_by_side_run_on();
        it_keeps_its_pattern_when_it_moves();
        its_fields_are_set_by_name();
        a_space_or_a_place_is_covered();
        pictures_and_placements_it_names_are_loaded();
    }

    // the colour at a place in the world, whatever stands there
    fn colour(surface: &mut Surface, world: &Matrix4x4, at: [f32; 3]) -> [u8; 3] {
        surface.model(world).unwrap();
        // into the form's own space
        let m = &world.model;
        let d = [0, 1, 2].map(|i| at[i] - m[3][i]);
        let own = [0, 1, 2].map(|i| d[0] * m[i][0] + d[1] * m[i][1] + d[2] * m[i][2]);
        surface.at(own).unwrap().colour.bytes()
    }

    // a corner of the mesh in the world
    fn corners(surface: &mut Surface, world: &Matrix4x4) -> Vec<[f32; 3]> {
        surface
            .draw_calls(world)
            .iter()
            .flat_map(|call| {
                let m = call.matrix[0].model;
                call.mesh
                    .verticies
                    .iter()
                    .map(move |v| [0, 1, 2].map(|i| (0..3).map(|k| m[k][i] * v.position[k]).sum::<f32>() + m[3][i]))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn turned(x: f32, z: f32, look: [f32; 2]) -> Matrix4x4 {
        Matrix4x4::new(Vector3::new(x, 0.5, z), Quaternion::from_look_rotation(Vector3::new(look[0], 0.0, look[1]), Vector3::up()), Vector3::one())
    }

    fn pieces_side_by_side_run_on() {
        let whole = |width: f32, depth: f32| {
            let mut surface = sized(width, depth);
            (surface.aged, surface.age) = (true, 1.0);
            surface
        };
        // a floor of 8 by 4 metres, and the same in two, one of them turned a quarter
        let mut long = whole(8.0, 4.0);
        let mut left = whole(4.0, 4.0);
        let mut right = whole(4.0, 4.0);
        let (a, b, c) = (turned(3.0, 7.0, [0.0, 1.0]), turned(1.0, 7.0, [0.0, 1.0]), turned(5.0, 7.0, [1.0, 0.0]));
        for k in 0..200 {
            let at = [-1.0 + (k % 20) as f32 * 0.4 + 0.03, 0.5, 5.0 + (k / 20) as f32 * 0.4 + 0.03];
            let part = if at[0] < 3.0 { colour(&mut left, &b, at) } else { colour(&mut right, &c, at) };
            assert_eq!(colour(&mut long, &a, at), part, "{at:?}");
        }
        for (surface, world, lo, hi) in [(&mut long, &a, [-1.0, 5.0], [7.0, 9.0]), (&mut right, &c, [3.0, 5.0], [7.0, 9.0])] {
            let list = corners(surface, world);
            for (i, k) in [(0, 0), (2, 1)] {
                let ends = list
                    .iter()
                    .fold([f32::MAX, f32::MIN], |x, p| [x[0].min(p[i]), x[1].max(p[i])]);
                assert!((ends[0] - lo[k]).abs() < 1e-3 && (ends[1] - hi[k]).abs() < 1e-3, "{ends:?}");
            }
            assert!(list.iter().all(|p| (p[1] - 0.5).abs() < 1e-4));
        }
        // two walls that meet at a corner of a room, whose pieces go round it
        let wall = || {
            let mut surface = whole(4.0, 3.0);
            surface.upright = true;
            surface
        };
        let (mut north, mut east) = (wall(), wall());
        let (a, b) = (turned(2.0, 0.0, [0.0, 1.0]), turned(4.0, 2.0, [-1.0, 0.0]));
        let mut same = 0;
        for k in 0..30 {
            let up = 0.55 + k as f32 * 0.09;
            let (l, r) = (colour(&mut north, &a, [3.97, up, 0.0]), colour(&mut east, &b, [4.0, up, 0.03]));
            same += ((0..3).map(|i| l[i].abs_diff(r[i])).max().unwrap() < 40) as i32;
        }
        assert!(same > 20, "{same}");
        for p in corners(&mut east, &b) {
            assert!((p[0] - 4.0).abs() < 1e-3 && (-1e-3..=4.001).contains(&p[2]) && (0.499..=3.501).contains(&p[1]), "{p:?}");
        }
    }

    fn it_keeps_its_pattern_when_it_moves() {
        let mut floor = Surface::new(slabs());
        let first = floor.model(&at(3.0, 9.0)).unwrap().sheets[0].0.clone();
        let calls = floor.draw_calls(&at(8.0, 2.0));
        assert!(Arc::ptr_eq(&first, &calls[0].mesh));
        let list = corners(&mut floor, &at(8.0, 2.0));
        assert!(
            list.iter()
                .all(|p| (p[0] - 8.0).abs() < 2.001 && (p[2] - 2.0).abs() < 2.001 && (p[1] + 1.6).abs() < 1e-3),
            "{list:?}"
        );
    }

    fn its_fields_are_set_by_name() {
        let mut floor = Surface::new(slabs());
        for (field, value) in [("seed", "3"), ("width", "6"), ("depth", "2"), ("texels", "8"), ("aged", "true"), ("age", "0"), ("cast_shadows", "true"), ("lift", "0.1"), ("nonsense", "x")] {
            floor.apply(field, value);
        }
        let calls = floor.draw_calls(&at(0.0, 9.0));
        assert!(calls.len() == 1 && calls[0].cast_shadow);
        let laid = floor.model(&at(0.0, 9.0)).unwrap().surface.clone();
        assert_eq!((laid.texel(), laid.place().floors[0].max[0]), (0.125, 3.0));
        assert!(
            laid.floor_at([0.0, 9.0])
                .layers
                .iter()
                .all(|x| x.amount == 0.0),
            "it is newly laid"
        );
        floor.apply("age", "1");
        assert!(!Arc::ptr_eq(&laid, &floor.model(&at(0.0, 9.0)).unwrap().surface));
        floor.over = true;
        floor.age = 0.0;
        assert!(floor.draw_calls(&at(0.0, 9.0)).is_empty(), "nothing lies over what is new");
        // red all over
        floor.over = false;
        floor.tint = Color::new_0255(255, 0, 0, 255);
        assert_eq!(colour(&mut floor, &at(0.0, 9.0), [0.0, -1.6, 9.0]), [255, 0, 0]);
    }

    fn a_space_or_a_place_is_covered() {
        let mut floor = Surface::new(slabs());
        floor.walls = 2.0;
        floor.space = Some(Arc::new(SpaceAsset::new(Space::new(10, 6, 1.0))));
        let laid = floor.model(&at(0.0, 9.0)).unwrap().surface.clone();
        assert_eq!((laid.place().floors.len(), laid.place().faces.len()), (1, 4));
        floor.set_place(Place {
            columns: vec![Column::round([0.0; 3], 0.4, 3.0, 12)],
            ..Place::default()
        });
        assert_eq!(
            floor
                .model(&at(0.0, 9.0))
                .unwrap()
                .surface
                .place()
                .columns
                .len(),
            1
        );
        assert!(!floor.draw_calls(&at(0.0, 9.0)).is_empty());
    }

    fn pictures_and_placements_it_names_are_loaded() {
        use curio_core::{AssetDatabaseListing, Assets};
        let placement = b"maps: [{ id: sunny, type: tag, values: { sun: 1 } }]".to_vec();
        Assets::append_listing("yard.placement".to_string(), 191, AssetDatabaseListing::Embedded(placement));
        // a white dot, as a png
        let png = [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 248, 255, 255, 63, 0, 5, 254, 2, 254, 13, 239, 70, 184, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ];
        Assets::append_listing("dot.png".to_string(), 192, AssetDatabaseListing::Embedded(png.to_vec()));
        let text = "age: 1\nplacement: yard.placement\nlayers: [{ id: a, type: stain, amount: 1, needs: { sunny: [0.5, 1] } }, { id: b, type: mark, picture: dot.png, strength: 1 }]";
        let asset = SurfaceAsset::from_bits(&text.as_bytes().to_vec());
        let mut space = Space::new(20, 20, 1.0);
        space.tag_where("sun", |x| x[0] < 10.0);
        let laid = asset.lay(&Place::of_space(space, 0.0), &Default::default());
        assert!(laid.fixes.is_empty(), "{:?}", laid.fixes);
        assert!(laid.floor_at([4.0, 10.0]).amount("a") > 0.9 && laid.floor_at([15.0, 10.0]).amount("a") == 0.0);
        assert_eq!(laid.floor_at([10.0, 10.0]).colour.bytes(), [255; 3]);
        let missing = SurfaceAsset::from_bits(&text.replace("yard.", "other.").as_bytes().to_vec()).lay(&Place::default(), &Default::default());
        assert!(
            missing
                .fixes
                .iter()
                .any(|x| x.to_string().contains("there is no `other.placement`"))
        );
    }
}
