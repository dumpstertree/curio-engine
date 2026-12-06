use crate::fs_ops;
use crate::preview::preview_impulse::PreviewImpulse;
use crate::preview::preview_ui_event::PreviewUiEvent;
use crate::preview::{PreviewRequest, PREVIEW_LOG, PREVIEW_REPORT, PREVIEW_REQUEST};
use crate::runner::capture::{record_readback, ReadbackBuffers, PREVIEW_FRAME};
use curio_core::{AssetCache, AssetDatabase, AssetDatabaseListing, AssetPipeline, Curio, CurioCommon, Formation, Gpu, GraphicsMapping, Identity, InputMapping, Logger, NetworkModes, Seat, Services, Severity, Vector2, Version};
use egui_wgpu::wgpu::{CommandEncoderDescriptor, Device, Extent3d, Queue, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor};
use gameplay::system_component_default_gameplay::SystemComponentDefaultGameplay;
use input::SystemComponentDefaultInput;
use rendering::SystemComponentDefaultGraphics;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use time::SystemComponentDefaultTime;

const MAX_SIDE: u32 = 4096;

/// A Curio built from the engine's own plugins, stepped on the game runner's thread with the same GPU device.
/// It owns the editor's copy of curio_core's `Services`; a game loaded from its `.so` has its own copy.
/// It only steps while a preview is on screen, and survives a panic in the engine by rebuilding the Curio.
pub struct PreviewRunner {
    // the Services points into these two boxes, so they are never replaced, only their contents
    logger: Box<Logger>,
    assets: Box<AssetPipeline>,
    services: Box<Services>,
    device: Arc<Device>,
    queue: Arc<Queue>,
    capture_texture: Texture,
    readback: ReadbackBuffers,
    curio: Option<Box<Curio>>,
    /// project root and asset epoch the asset pipeline was built for
    assets_built_for: Option<(String, u64)>,
}

impl PreviewRunner {
    pub fn new(device: Arc<Device>, queue: Arc<Queue>) -> PreviewRunner {
        let mut logger = Box::new(Logger::new(Severity::Warning));
        let mut assets = Box::new(AssetPipeline::new(AssetCache::new(100), AssetDatabase::new()));
        let capture_texture = create_capture(&device, 1, 1);
        let services = Box::new(Services {
            assets: assets.as_mut() as *mut AssetPipeline,
            logger: logger.as_mut() as *mut Logger,
            gpu: Gpu {
                device: Arc::as_ptr(&device) as *const (),
                queue: Arc::as_ptr(&queue) as *const (),
                // the graphics plugin skips its own capture copy when this is null; the readback reads the target itself
                capture_texture: std::ptr::null(),
                capture_width: 1,
                capture_height: 1,
            },
            fixed_delta_time: 0.0,
        });
        Services::set(services.as_ref() as *const Services);
        let readback = ReadbackBuffers::new_for_slot(device.clone(), 1, 1, &PREVIEW_FRAME);
        PreviewRunner {
            logger,
            assets,
            services,
            device,
            queue,
            capture_texture,
            readback,
            curio: None,
            assets_built_for: None,
        }
    }

    pub fn is_shown(&self) -> bool {
        PREVIEW_REQUEST.lock().is_shown()
    }

    /// One engine frame, if a preview is on screen.
    pub fn step(&mut self) {
        let request = PREVIEW_REQUEST.lock().clone();
        if !request.is_shown() {
            return;
        }
        self.resize(request.width.clamp(1, MAX_SIDE), request.height.clamp(1, MAX_SIDE));

        let built_for = (request.project_root.clone(), request.asset_epoch);
        if self.assets_built_for.as_ref() != Some(&built_for) {
            self.rebuild_assets(&request.project_root);
            self.assets_built_for = Some(built_for);
        }

        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| self.frame())) {
            self.fail(payload, &request);
        }
        self.drain_log();
    }

    fn frame(&mut self) {
        if self.curio.is_none() {
            self.curio = Some(Box::new(build_curio()));
        }
        let Some(curio) = self.curio.as_mut() else { return };
        curio.update();

        let (width, height) = (self.capture_texture.width(), self.capture_texture.height());
        self.readback.blocking_collect_and_push(width, height);
        let view = self
            .capture_texture
            .create_view(&TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor { label: Some("curio_preview_encoder") });
        curio.render(&self.capture_texture, &view, &mut encoder);
        record_readback(&mut encoder, &self.capture_texture, &self.readback.write_buf);
        self.queue.submit(std::iter::once(encoder.finish()));
        self.readback.kick_map();
    }

    fn fail(&mut self, payload: Box<dyn std::any::Any + Send>, request: &PreviewRequest) {
        let message = payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "panic with no message".to_string());
        // a Curio that panicked mid-frame may hold RefCell borrows; dropping it could panic again, so it is leaked
        if let Some(curio) = self.curio.take() {
            std::mem::forget(curio);
        }
        self.readback.reset();
        let mut report = PREVIEW_REPORT.lock();
        report.generation = request.generation;
        report.ready = true;
        report.failed = Some((request.generation, request.asset_epoch));
        report.error = Some(format!("The engine panicked while showing this: {message}"));
        report.ui_boxes.clear();
        PREVIEW_LOG
            .lock()
            .push(format!("[ERROR]: preview: {message}"));
    }

    fn resize(&mut self, width: u32, height: u32) {
        if self.capture_texture.width() == width && self.capture_texture.height() == height {
            return;
        }
        self.readback.reset();
        self.capture_texture = create_capture(&self.device, width, height);
        self.readback = ReadbackBuffers::new_for_slot(self.device.clone(), width, height, &PREVIEW_FRAME);
        self.services.gpu.capture_width = width;
        self.services.gpu.capture_height = height;
    }

    /// Lists every asset in the project's manifest by its uri, as a game's generated listing does, read fresh from disk.
    fn rebuild_assets(&mut self, project_root: &str) {
        let mut database = AssetDatabase::new();
        for entry in fs_ops::read_manifest(project_root) {
            if let Ok(bytes) = std::fs::read(format!("{project_root}/{}", entry.uri)) {
                if !bytes.is_empty() {
                    database.append_listing(entry.uri, entry.id, AssetDatabaseListing::Embedded(bytes));
                }
            }
        }
        *self.assets = AssetPipeline::new(AssetCache::new(100), database);
    }

    fn drain_log(&mut self) {
        let lines: Vec<String> = self
            .logger
            .drain()
            .into_iter()
            .filter_map(|(severity, message)| match severity {
                Severity::Info => None,
                Severity::Warning => Some(format!("[WARN]: preview: {message}")),
                Severity::Error => Some(format!("[ERROR]: preview: {message}")),
            })
            .collect();
        if !lines.is_empty() {
            PREVIEW_LOG.lock().extend(lines);
        }
    }
}

fn build_curio() -> Curio {
    // one local seat over the whole capture; networking is left out, a preview has no peers
    let seat = Seat::new(GraphicsMapping::new(Vector2::zero(), Vector2::one()), vec![InputMapping::new(vec![], vec![])], NetworkModes::LocalHost);
    let mut curio = Curio::create()
        .identity(Identity::new("curio-editor-preview", "", Version::new(0, 1, 0)))
        .plugin(SystemComponentDefaultTime::new())
        .plugin(SystemComponentDefaultGraphics::new())
        .plugin(SystemComponentDefaultInput::new())
        .plugin(SystemComponentDefaultGameplay::<PreviewImpulse, PreviewUiEvent>::new())
        .formation(Formation::custom(vec![seat]))
        .imbue();
    curio.window_opened();
    curio
}

fn create_capture(device: &Device, width: u32, height: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("curio_preview_capture"),
        size: Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8UnormSrgb,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
