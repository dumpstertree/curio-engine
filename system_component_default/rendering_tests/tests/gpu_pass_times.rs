//! The graphics plugin times each render pass on the GPU (f-x8mz): shadow passes per seat, the 3D pass and each post-process,
//! read back after the frame without waiting, and an untouched ui overlay records no pass.

use curio_core::{AssetCache, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, NetworkModes, PluginCommon, Seat, Services, Severity, Vector2, Vector3};
use egui_wgpu::wgpu::{
    Backends, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, PowerPreference, Queue, RequestAdapterOptions, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use lighting::SysRecordSun;
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;

const SIZE: (u32, u32) = (320, 180);

// None when the machine has no adapter, or one without timestamp queries
fn device() -> Option<(&'static Device, &'static Queue)> {
    let instance = Instance::new(&InstanceDescriptor { backends: Backends::all(), ..Default::default() });
    let adapter = instance
        .request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        })
        .block_on()?;
    if !adapter.features().contains(Features::TIMESTAMP_QUERY) {
        return None;
    }
    let (device, queue) = adapter
        .request_device(
            &DeviceDescriptor {
                label: Some("gpu pass times test"),
                required_features: Features::TIMESTAMP_QUERY,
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

// encodes and submits one frame, then tells the plugin it was submitted, waiting for the GPU only when asked
fn render(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, wait: bool) -> Result<(), String> {
    let (width, height) = SIZE;
    let output = device.create_texture(&TextureDescriptor {
        label: Some("swapchain stand-in"),
        size: Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = output.create_view(&TextureViewDescriptor::default());
    device.push_error_scope(ErrorFilter::Validation);
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("gpu pass times test") });
    graphics.render(&output, &view, &mut encoder, ledgers, &mut Vec::new());
    queue.submit(std::iter::once(encoder.finish()));
    if wait {
        device.poll(Maintain::Wait);
    }
    graphics.render_submitted();
    match device.pop_error_scope().block_on() {
        Some(error) => Err(error.to_string()),
        None => Ok(()),
    }
}

#[test]
fn each_pass_gets_its_gpu_time() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter with timestamp queries: the gpu pass times test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network.clone()), Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![
        Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::new(0.5, 1.0)), Vec::new(), NetworkModes::LocalHost),
        Seat::new(GraphicsMapping::new(Vector2::new(0.5, 0.0), Vector2::one()), Vec::new(), NetworkModes::LocalHost),
    ]);
    graphics.set_formation(&mut ledgers, &formation);
    // each seat's sun differs and turns every frame, so neither seat shares or reuses a shadow map and both are drawn each frame
    let turn_suns = |ledgers: &mut Vec<Ledger>, frame: usize| {
        for (seat, ledger) in ledgers.iter_mut().enumerate() {
            ledger.write::<SysRecordSun>(|sun| {
                sun.cast_shadows = true;
                sun.direction = Vector3::new(0.3 + seat as f32 * 0.2 + frame as f32 * 0.01, -1.0, 0.2);
            });
        }
    };

    // frames submitted back to back without waiting: more than the timer can have in flight, so some go untimed instead of stalling
    for frame in 0..12 {
        turn_suns(&mut ledgers, frame);
        render(&mut graphics, &mut ledgers, device, queue, false).expect("a timed frame failed validation");
    }
    turn_suns(&mut ledgers, 12);
    render(&mut graphics, &mut ledgers, device, queue, true).expect("a timed frame failed validation");

    let gpu = graphics
        .drain_gpu_profile()
        .expect("the graphics plugin times the gpu");
    assert!(gpu.available);
    let names: Vec<&str> = gpu.samples.iter().map(|x| x.name.as_str()).collect();
    assert!(names.contains(&"shadow seat 0"), "{:?}", names);
    assert!(names.contains(&"shadow seat 1"), "{:?}", names);
    assert!(names.contains(&"3d"), "{:?}", names);
    assert!(names.iter().any(|x| x.starts_with("post ")), "{:?}", names);
    // no ui boxes, so no ui pass was drawn and none is timed
    assert!(!names.contains(&"ui overlay"), "{:?}", names);
    assert!(
        gpu.samples
            .iter()
            .all(|x| x.micros >= 0.0 && x.micros < 1_000_000.0),
        "{:?}",
        gpu.samples
    );
    assert_eq!(gpu.total_micros, gpu.samples.iter().map(|x| x.micros).sum::<f64>());

    // drained: nothing new until another frame is read back
    let again = graphics.drain_gpu_profile().unwrap();
    assert!(again.available);
    assert!(!again.is_measured());
}
