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
    use gameplay::traits_internal::world_context_common::ContextCommon;
    use lighting::SysRecordSun;
    use plants::{Plant, PlantAsset};
    use plants_core::STARTING_POINTS;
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
                    label: Some("plant facet test"),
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
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("plant facet test") });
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
        Matrix4x4::new(Vector3::new(x, -3.0, z), Quaternion::identity(), Vector3::one())
    }

    #[test]
    fn the_plant_facet_draws_a_plant_in_a_game() {
        let Some((device, queue)) = device() else {
            println!("no gpu adapter: the plant facet test is skipped");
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
            .find(|h| h.name() == "plants::habit::draw_plants::Instance")
            .expect("the plant habit is not registered");
        let mut context = Context3D::new(std::rc::Rc::new(std::cell::RefCell::new(hecs::World::new())));
        let mut nerve = Nerve::new(network);
        let oak = Arc::new(PlantAsset::from_bits(&STARTING_POINTS[0].1.as_bytes().to_vec()));
        let near = context
            .spawner("oak")
            .facet(Transform3D::default())
            .facet(Plant::new(oak.clone()))
            .spawn();
        near.edit_facet::<Transform3D>(|t| t.ws_matrix = at(0.0, 9.0));

        habit.did_tick(&mut ledgers[0], &mut context, &mut nerve);
        let calls = ledgers[0].read::<SysRecordRendering>().draw_calls.clone();
        assert_eq!(calls.len(), 2, "bark and leaves");
        assert!(calls[1].materials.cutout_shadows && !calls[0].materials.cutout_shadows, "only the leaves cut their shadows out");
        let full: usize = calls.iter().map(|x| x.mesh.indicies.len()).sum();
        let frame = render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap_or_else(|e| panic!("the frame failed validation: {e}"));
        assert!(frame.chunks(4).any(|p| p[1] > p[0] + 10), "no leaves were drawn");

        // far off it draws a cheaper level of the same plant
        near.edit_facet::<Transform3D>(|t| t.ws_matrix = at(0.0, 40.0));
        habit.did_tick(&mut ledgers[0], &mut context, &mut nerve);
        let far: usize = ledgers[0]
            .read::<SysRecordRendering>()
            .draw_calls
            .iter()
            .map(|x| x.mesh.indicies.len())
            .sum();
        assert!(far < full, "{far} is not fewer than {full}");
        render_and_read(&mut graphics, &mut ledgers, device, queue).unwrap();

        // between the two it fades from one to the other, and one of them casts the shadow
        let mut fading = Plant::new(oak.clone());
        let model = fading.model(&at(0.0, 9.0)).unwrap();
        let (from, over) = (model.levels[1].from, model.grown.level_fade);
        assert_eq!(model.levels_at(from - 0.1), vec![(0, 1.0)]);
        assert_eq!(model.levels_at(from + over), vec![(1, 1.0)]);
        let half = model.levels_at(from + over * 0.5);
        assert!(half.len() == 2 && half[0].0 == 0 && half[1].0 == 1);
        assert!((half[0].1 - 0.5).abs() < 1e-3 && (half[1].1 + 0.5).abs() < 1e-3, "{half:?}");
        let calls = fading.draw_calls(&at(0.0, 9.0), from + over * 0.5);
        assert_eq!(
            calls
                .iter()
                .map(|x| (x.fade > 0.0, x.cast_shadow))
                .collect::<Vec<_>>(),
            [(true, false), (true, false), (false, true), (false, true)]
        );

        // and it stays that plant when it moves
        let mut moving = Plant::new(oak.clone());
        let first = moving.model(&at(0.0, 9.0)).unwrap();
        assert!(Arc::ptr_eq(&first, &moving.model(&at(3.0, 9.0)).unwrap()));

        // seed 0 picks a plant from its place; a seed of its own does not change as it moves
        let seed_here = Plant::new(oak.clone()).seed_at(&at(0.0, 9.0));
        assert_ne!(seed_here, Plant::new(oak.clone()).seed_at(&at(5.0, 9.0)));
        let mut own = Plant::new(oak);
        own.seed = 12;
        assert_eq!(own.seed_at(&at(0.0, 9.0)), own.seed_at(&at(5.0, 9.0)));
        use gameplay::traits::field_override::FieldOverride;
        own.apply("cast_shadows", "false");
        own.apply("age", "0.3");
        let calls = own.draw_calls(&at(0.0, 9.0), 0.0);
        assert!(calls.iter().all(|x| !x.cast_shadow));
    }
}
