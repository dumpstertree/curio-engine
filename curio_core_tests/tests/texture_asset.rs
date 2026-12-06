//! TextureAsset uploads on a real device (lavapipe is enough). A test binary of its own, because the upload
//! reads the gpu from the process-wide Services and the unit tests in src/ install one with no device.

use curio_core::{AssetCache, AssetCommon, AssetDatabase, AssetPipeline, Gpu, Logger, Services, Severity, TextureAsset};
use egui_wgpu::wgpu::{Backends, Device, DeviceDescriptor, Features, Instance, InstanceDescriptor, Limits, PowerPreference, Queue, RequestAdapterOptions, TextureFormat};
use image::{ColorType, ImageOutputFormat};
use pollster::FutureExt;
use std::io::Cursor;
use std::sync::OnceLock;

// false when the machine has no adapter at all
fn stand_up_services() -> bool {
    static READY: OnceLock<bool> = OnceLock::new();
    *READY.get_or_init(|| {
        let Some((device, queue)) = device() else { return false };
        let services: *mut Services = Box::into_raw(Box::new(Services {
            logger: Box::into_raw(Box::new(Logger::new(Severity::Info))),
            assets: Box::into_raw(Box::new(AssetPipeline::new(AssetCache::new(10), AssetDatabase::new()))),
            gpu: Gpu {
                device: device as *const Device as *const (),
                queue: queue as *const Queue as *const (),
                capture_texture: std::ptr::null(),
                capture_width: 1,
                capture_height: 1,
            },
            fixed_delta_time: 0.0,
        }));
        Services::set(services);
        true
    })
}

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
                label: Some("texture asset test"),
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

fn png(width: u32, height: u32, color: ColorType) -> Vec<u8> {
    let channels = color.bytes_per_pixel() as usize;
    let pixels: Vec<u8> = (0..(width * height) as usize * channels)
        .map(|i| (i * 37) as u8)
        .collect();
    let image = match color {
        ColorType::Rgba8 => image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(width, height, pixels).unwrap()),
        ColorType::Rgb8 => image::DynamicImage::ImageRgb8(image::RgbImage::from_raw(width, height, pixels).unwrap()),
        ColorType::L8 => image::DynamicImage::ImageLuma8(image::GrayImage::from_raw(width, height, pixels).unwrap()),
        _ => unreachable!(),
    };
    let mut bytes = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut bytes), ImageOutputFormat::Png)
        .unwrap();
    bytes
}

fn load(width: u32, height: u32, color: ColorType) {
    if !stand_up_services() {
        eprintln!("no gpu adapter, skipping");
        return;
    }
    let texture = TextureAsset::from_bits(&png(width, height, color));
    assert_eq!((texture.texture.width(), texture.texture.height()), (width, height));
    assert_eq!(texture.texture.format(), TextureFormat::Rgba8UnormSrgb);
}

#[test]
fn loads_rgba_power_of_two() {
    load(4, 4, ColorType::Rgba8);
}

#[test]
fn loads_rgba_with_sides_not_power_of_two() {
    load(3, 2, ColorType::Rgba8);
}

#[test]
fn loads_rgb_without_alpha() {
    load(2, 2, ColorType::Rgb8);
}

#[test]
fn loads_greyscale_with_odd_sides() {
    load(5, 7, ColorType::L8);
}
