//! The ui overlay pass carries GPU timestamps when it draws, and says it drew nothing when there were no boxes,
//! so the profiler never reads a timestamp no pass wrote (f-x8mz). A binary of its own: it needs a device with timestamp queries.

use curio_core::{AssetCache, AssetDatabase, AssetPipeline, Color, CurioNetwork, CurioNetworkParticipant, Gpu, GraphicsMapping, Ledger, Logger, NetworkModes, Services, Severity, Vector2};
use egui_wgpu::wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, Extent3d, Features, Instance, InstanceDescriptor, Limits, Maintain, MapMode, PowerPreference, QuerySetDescriptor, QueryType, Queue, RenderPassTimestampWrites, RequestAdapterOptions, TextureDescriptor,
    TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
};
use gameplay::form_guid::FormGuid;
use pollster::FutureExt;
use ui_overlay::{SysRecordUi, UiDrawCall, UiKind, UiOverlayPass, UiRect};

const WIDTH: u32 = 128;
const HEIGHT: u32 = 32;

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
                label: Some("timed ui pass test"),
                required_features: Features::TIMESTAMP_QUERY,
                required_limits: Limits::default(),
                memory_hints: Default::default(),
            },
            None,
        )
        .block_on()
        .ok()?;
    let (device, queue): (&'static Device, &'static Queue) = (Box::leak(Box::new(device)), Box::leak(Box::new(queue)));
    let services: *mut Services = Box::into_raw(Box::new(Services {
        logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
        assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
        gpu: Gpu {
            device: device as *const Device as *const (),
            queue: queue as *const Queue as *const (),
            capture_texture: std::ptr::null(),
            capture_width: WIDTH,
            capture_height: HEIGHT,
        },
        fixed_delta_time: 0.0,
    }));
    Services::set(services);
    Some((device, queue))
}

fn screen(draw_calls: Vec<UiDrawCall>) -> Vec<Ledger> {
    let network = CurioNetwork::new(vec![CurioNetworkParticipant::new(0, NetworkModes::LocalHost)], 0);
    let mut ledger = Ledger::new(network);
    ledger.write::<SysRecordUi>(|screen| {
        screen.viewport = Vector2::new(WIDTH as f32, HEIGHT as f32);
        screen.draw_calls = draw_calls;
    });
    vec![ledger]
}

// draws one frame with timestamps on the ui pass: whether it drew, and its (begin, end) ticks
fn timed_frame(pass: &mut UiOverlayPass, ledgers: &mut Vec<Ledger>, device: &Device, queue: &Queue) -> (bool, u64, u64) {
    let target = device.create_texture(&TextureDescriptor {
        label: Some("timed ui pass target"),
        size: Extent3d { width: WIDTH, height: HEIGHT, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = target.create_view(&TextureViewDescriptor::default());
    let query_set = device.create_query_set(&QuerySetDescriptor { label: None, ty: QueryType::Timestamp, count: 2 });
    let resolve = device.create_buffer(&BufferDescriptor {
        label: None,
        size: 16,
        usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = device.create_buffer(&BufferDescriptor {
        label: None,
        size: 16,
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("timed ui pass test") });
    let writes = RenderPassTimestampWrites {
        query_set: &query_set,
        beginning_of_pass_write_index: Some(0),
        end_of_pass_write_index: Some(1),
    };
    let mappings = vec![GraphicsMapping::new(Vector2::zero(), Vector2::one())];
    let drew = pass.draw_ui_overlays_timed(ledgers, &mut encoder, &view, &mappings, Some(writes));
    if !drew {
        queue.submit(std::iter::once(encoder.finish()));
        return (false, 0, 0);
    }
    encoder.resolve_query_set(&query_set, 0..2, &resolve, 0);
    encoder.copy_buffer_to_buffer(&resolve, 0, &readback, 0, 16);
    queue.submit(std::iter::once(encoder.finish()));
    readback.slice(..).map_async(MapMode::Read, |_| {});
    device.poll(Maintain::Wait);
    let ticks: Vec<u64> = readback
        .slice(..)
        .get_mapped_range()
        .chunks(8)
        .map(|x| u64::from_le_bytes(x.try_into().unwrap()))
        .collect();
    (true, ticks[0], ticks[1])
}

#[test]
fn a_drawn_ui_pass_writes_its_timestamps_and_an_empty_one_draws_nothing() {
    let Some((device, queue)) = device() else {
        println!("no gpu adapter with timestamp queries: the timed ui pass test is skipped");
        return;
    };
    let mut pass = UiOverlayPass::new();

    let mut empty = screen(vec![]);
    assert!(!timed_frame(&mut pass, &mut empty, device, queue).0, "a screen with no boxes must not record a ui pass");

    let block = UiDrawCall::new(UiRect::new(0.0, 0.0, 64.0, 32.0), Color::white(), UiKind::Block, 0.0, String::new(), 12.0, FormGuid::from_u128(0), 0);
    let mut boxes = screen(vec![block]);
    let (drew, begin, end) = timed_frame(&mut pass, &mut boxes, device, queue);
    assert!(drew, "a screen with a box must record the ui pass");
    assert!(end >= begin && end > 0, "the ui pass wrote no timestamps: begin {} end {}", begin, end);
}
