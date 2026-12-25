use curio_core::{AssetCache, AssetDatabase, AssetPipeline, Gpu, Logger, Services, Severity};
use egui_wgpu::wgpu::{Backends, Device, DeviceDescriptor, Features, Instance, InstanceDescriptor, Limits, PowerPreference, Queue, RequestAdapterOptions};
use pollster::FutureExt;
use std::sync::{Mutex, MutexGuard, OnceLock};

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
                label: Some("cover editor test"),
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
            capture_width: 64,
            capture_height: 64,
        },
        fixed_delta_time: 0.0,
    }));
    Services::set(services);
}

/// A GPU and the engine's services, as the editor gives a plugin; none on a machine with no adapter. Held by one test at a
/// time, as the editor shows one cover at a time: several at once take gigabytes.
pub fn gpu() -> Option<MutexGuard<'static, ()>> {
    static READY: OnceLock<bool> = OnceLock::new();
    static TURN: Mutex<()> = Mutex::new(());
    // a test that failed in its turn does not take the others down with it
    let turn = TURN.lock().unwrap_or_else(|x| x.into_inner());
    let ready = *READY.get_or_init(|| match device() {
        Some((device, queue)) => {
            stand_up_services(device, queue);
            true
        }
        None => false,
    });
    ready.then_some(turn)
}

/// Hands over what was uploaded, as the editor does at the end of every frame: it would pile up otherwise.
pub fn end_frame() {
    let gpu = &Services::get().gpu;
    gpu.queue().submit(std::iter::empty());
    gpu.device().poll(egui_wgpu::wgpu::Maintain::Wait);
}
