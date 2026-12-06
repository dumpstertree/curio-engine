//! SystemComponentDefaultGraphics on a real device (lavapipe is enough), at capture sizes other than 1280x720.
//! A test binary of its own, because the graphics read the gpu from the process-wide Services.

use curio_core::{AssetCache, AssetDatabase, AssetPipeline, CurioNetwork, CurioNetworkParticipant, Formation, Gpu, GraphicsMapping, Ledger, Logger, NetworkModes, PluginCommon, Seat, Services, Severity, Vector2};
use egui_wgpu::wgpu::{
    Backends, CommandEncoderDescriptor, Device, DeviceDescriptor, ErrorFilter, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, PowerPreference, Queue, RequestAdapterOptions, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use pollster::FutureExt;
use rendering::SystemComponentDefaultGraphics;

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
                label: Some("render targets test"),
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

fn stand_up_services(device: &'static Device, queue: &'static Queue, (width, height): (u32, u32)) -> *mut Services {
    let services: *mut Services = Box::into_raw(Box::new(Services {
        logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
        assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
        gpu: Gpu {
            device: device as *const Device as *const (),
            queue: queue as *const Queue as *const (),
            capture_texture: std::ptr::null(),
            capture_width: width,
            capture_height: height,
        },
        fixed_delta_time: 0.0,
    }));
    Services::set(services);
    services
}

// renders one frame into a swapchain stand-in of the capture size; Some(message) on a validation error
fn render_frame(graphics: &mut SystemComponentDefaultGraphics, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue, (width, height): (u32, u32)) -> Option<String> {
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
    let view = output.create_view(&TextureViewDescriptor::default());
    device.push_error_scope(ErrorFilter::Validation);
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("render targets test") });
    graphics.render(&output, &view, &mut encoder, ledgers, &mut Vec::new());
    queue.submit(std::iter::once(encoder.finish()));
    device.poll(Maintain::Wait);
    device
        .pop_error_scope()
        .block_on()
        .map(|error| error.to_string())
}

#[test]
fn the_3d_pass_follows_the_capture_size_and_its_changes() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter: the render targets test is skipped");
        return;
    };
    let large = (1920, 1080);
    let small = (640, 360);
    let services = stand_up_services(device, queue, large);

    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledgers = vec![Ledger::new(network)];
    let mut graphics = SystemComponentDefaultGraphics::new();
    let formation = Formation::custom(vec![Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), Vec::new(), NetworkModes::LocalHost)]);
    graphics.set_formation(&mut ledgers, &formation);

    // a full-screen viewport larger than a 1280x720 target is a validation error
    let error = render_frame(&mut graphics, &mut ledgers, device, queue, large);
    assert_eq!(error, None, "a 1920x1080 frame failed validation");

    // a window resize changes the capture size between frames
    unsafe {
        (*services).gpu.capture_width = small.0;
        (*services).gpu.capture_height = small.1;
    }
    let error = render_frame(&mut graphics, &mut ledgers, device, queue, small);
    assert_eq!(error, None, "a frame after shrinking the capture to 640x360 failed validation");
}
