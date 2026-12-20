//! On a device without timestamp queries the graphics plugin still renders, and reports GPU timing as unavailable (f-x8mz).

use curio_core::{AssetCache, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, NetworkModes, PluginCommon, Seat, Services, Severity, Vector2};
use egui_wgpu::wgpu::{
    Backends, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, PowerPreference, Queue, RequestAdapterOptions, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;

const SIZE: (u32, u32) = (320, 180);

// a device that never asked for timestamp queries, as on hardware without them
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
                label: Some("no timestamps test"),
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

#[test]
fn without_timestamp_queries_gpu_timing_is_unavailable() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the unavailable gpu timing test is skipped");
        return;
    };
    stand_up_services(device, queue);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);

    let (width, height) = SIZE;
    for _ in 0..3 {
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
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("no timestamps test") });
        graphics.render(&output, &view, &mut encoder, &mut ledgers, &mut Vec::new());
        queue.submit(std::iter::once(encoder.finish()));
        device.poll(Maintain::Wait);
        graphics.render_submitted();
        if let Some(error) = device.pop_error_scope().block_on() {
            panic!("a frame without timestamp queries failed validation: {}", error);
        }
    }

    let gpu = graphics
        .drain_gpu_profile()
        .expect("the graphics plugin reports on the gpu");
    assert!(!gpu.available);
    assert!(!gpu.is_measured());
}
