//! The game runner thread. **Reverted to a fully private headless wgpu
//! device** (see `capture.rs`'s doc comment for the full reasoning) — this
//! thread now shares no GPU resource with eframe's own rendering, which is
//! what the original Tauri build did too and is what makes this reliable:
//! nothing else in the process ever touches this `Device`/`Queue`/
//! `capture_texture`, so there's no lock contention or ordering dependency
//! with the UI thread's own paint loop to race against.
//!
//! Frames leave this thread as plain RGBA bytes via `capture::push_frame`,
//! picked up by `center_panel.rs` each repaint and uploaded into a
//! persistent `egui::TextureHandle`.
//!
//! Differences from the original Tauri build's `runner2.rs`, everything
//! else preserved:
//! - No `PROJECT`/`SHARED_DATA` `unsafe static`s — project info is passed in
//!   via `Arc<Mutex<Project>>`, and the latest snapshot is published through
//!   `SharedGameData` (a process-wide `Lazy<Mutex<_>>`, since the UI thread
//!   needs to read it from anywhere — but `Mutex` not `unsafe`).
//! - No Tauri `Channel`; frames are published via `capture::push_frame`
//!   instead (a `Mutex<Option<Frame>>` slot — see that module).
//!
//! Confirmed against the real `curio_core` (not guessed — corrected
//! directly from a working build): `Services` has an `assets: *mut
//! AssetLoader` field alongside `logger`, constructed the same way
//! (`self.assets.as_mut() as *mut AssetLoader`); `AssetLoader::new` takes
//! an `AssetCache` and `AssetDatabase`; and this wgpu version's
//! `Adapter::request_device` takes a second `Option<&Path>` trace-path
//! argument (`None` here).

use crate::preview::{PreviewRunner, PREVIEW_LOG};
use crate::runner::{
    capture::{lock_process_memory, record_readback, ReadbackBuffers, CAPTURE_HEIGHT, CAPTURE_WIDTH},
    plugin_loader::{self, load_library},
};

use curio_core::AssetDatabase;
use curio_core::AssetPipeline;
use curio_core::{AssetCache, Severity};
use curio_core::{AxisCode, ButtonCode, ButtonPressed, Vector3};
use curio_core::{ComponentState, Curio, CurioCommon, EditTarget, EditableField, FieldEdit, FrameProfile, Gpu, Logger, PluginGroupState, Project, Services};

use egui_wgpu::wgpu::{Adapter, CommandEncoderDescriptor, Device, DeviceDescriptor, Extent3d, Features, Instance, Limits, PowerPreference, Queue, RequestAdapterOptions, Texture, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor};

use libloading::Symbol;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use pollster::FutureExt;
use serde::{Deserialize, Serialize};

use std::{
    collections::VecDeque,
    path::Path,
    sync::{
        atomic::{AtomicPtr, Ordering},
        mpsc::Receiver,
        Arc,
    },
    time::{Duration, Instant},
};

// ─────────────────────────────────────────────────────────────────────────────
// Shared output snapshot — runner thread writes, UI thread reads
// ─────────────────────────────────────────────────────────────────────────────

/// How many frame totals the profiler graph keeps.
pub const PROFILE_HISTORY_LEN: usize = 240;
// about 15 seconds at 60 fps: enough for the slowest 1% to be more than a frame or two
const INTERVAL_HISTORY_LEN: usize = 900;

#[derive(Default, Clone)]
pub struct SharedGameData {
    // pub forms: FormsSnapshot,
    pub plugin: PluginGroupState,
    pub profile: FrameProfile,
    // every kept frame's profile, oldest first; kept here so the ui sees every frame (and the slowest) even when it repaints slower
    pub profile_history: VecDeque<FrameProfile>,
    // seconds from each frame's start to the next one's, oldest first; unlike a profile's total it includes every wait
    pub frame_intervals: VecDeque<f64>,
    // why the last Start did not start, until the ui takes it
    pub load_error: Option<String>,
    // the answer to the last Inspect, until the ui takes it
    pub editable: Option<(EditTarget, Vec<EditableField>)>,
}

pub static SHARED_DATA: Lazy<Mutex<SharedGameData>> = Lazy::new(|| Mutex::new(SharedGameData::default()));

/// The game's Logger, set once its GPU is up; the console drains it (see `EditorState::poll_logs`).
pub static GAME_LOGGER: AtomicPtr<Logger> = AtomicPtr::new(std::ptr::null_mut());

// ─────────────────────────────────────────────────────────────────────────────
// Input event
// ─────────────────────────────────────────────────────────────────────────────

/// A game input event forwarded from the viewport to the running Curio.
///
/// Carries curio's own typed codes (not raw widget/OS codes) so there is no
/// ambiguous numeric space where e.g. mouse buttons and keyboard keys could
/// collide. The viewport produces these via
/// [`crate::input_codes::egui_key_to_button_code`] and egui's pointer API.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum InputEvent {
    /// Keyboard key or mouse button (`ButtonCode::MousePrimary` / `MouseSecondary`).
    Button {
        code: ButtonCode,
        pressed: bool,
    },
    Axis {
        code: AxisCode,
        x: f32,
        y: f32,
    },
}

// ─────────────────────────────────────────────────────────────────────────────
// Messages
// ─────────────────────────────────────────────────────────────────────────────

pub enum GameMessage {
    Start,
    Stop,
    Pause,
    Resume,
    Resize(u32, u32),
    Input(InputEvent),
    /// Find out which fields of an object take edits
    Inspect(EditTarget),
    Edit(FieldEdit),
}

// ─────────────────────────────────────────────────────────────────────────────
// Runner state
// ─────────────────────────────────────────────────────────────────────────────

enum RunnerState {
    Stopped,
    Playing,
    Paused,
}

// ─────────────────────────────────────────────────────────────────────────────
// Loaded game plugin
// ─────────────────────────────────────────────────────────────────────────────

pub struct LoadedCurio {
    pub curio: Box<Curio>,
}

pub struct AppInstance {
    pub app_instance: LoadedCurio,
}

impl AppInstance {
    pub fn new(curio: LoadedCurio) -> Self {
        Self { app_instance: curio }
    }

    pub fn forward_input(&mut self, event: InputEvent) {
        match event {
            InputEvent::Button { code, pressed } => {
                let state = if pressed { ButtonPressed::Down } else { ButtonPressed::Up };
                self.app_instance.curio.input_button(code, state);
            }
            InputEvent::Axis { code, x, y } => {
                self.app_instance
                    .curio
                    .input_axis(code, Vector3::new(x, y, 0.0));
            }
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// GameRunner
// ─────────────────────────────────────────────────────────────────────────────

pub struct GameRunner {
    pub logger: Box<Logger>,
    pub assets: Box<AssetPipeline>,
    pub device: Option<Arc<Device>>,
    pub queue: Option<Arc<Queue>>,
    pub adapter: Option<Arc<Adapter>>,

    project: Arc<Mutex<Project>>,
    state: RunnerState,
    rx: Receiver<GameMessage>,
    services: Option<Box<Services>>,
    capture_texture: Option<Arc<Texture>>,
    surface_format: TextureFormat,
    loaded_app: Option<AppInstance>,
    // Render thread owns readback exclusively — no shared mutex needed
    readback: Option<ReadbackBuffers>,
    // asset previews share this thread and device (see `preview/preview_runner.rs`)
    preview: Option<PreviewRunner>,
}

impl GameRunner {
    pub fn new(rx: Receiver<GameMessage>, project: Arc<Mutex<Project>>) -> Self {
        Self {
            rx,
            project,
            logger: Box::new(Logger::new(Severity::Info)),
            assets: Box::new(AssetPipeline::new(AssetCache::new(100), AssetDatabase::new())),
            services: None,
            loaded_app: None,
            capture_texture: None,
            readback: None,
            preview: None,
            state: RunnerState::Stopped,
            surface_format: TextureFormat::Rgba8UnormSrgb,
            device: None,
            queue: None,
            adapter: None,
        }
    }

    // ── GPU setup ────────────────────────────────────────────────────────────
    // Private headless device — see this module's doc comment for why this
    // is deliberately NOT shared with eframe's own renderer.

    fn setup_gpu(&mut self) {
        let instance = Instance::new(&egui_wgpu::wgpu::InstanceDescriptor {
            backends: egui_wgpu::wgpu::Backends::VULKAN,
            ..Default::default()
        });

        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .block_on()
            .expect("No Vulkan adapter found.");

        let (device, queue) = adapter
            .request_device(
                &DeviceDescriptor {
                    label: Some("curio_headless_device"),
                    // timestamp queries only where the adapter has them: the profiler then reports GPU timing as unavailable
                    required_features: Features::POLYGON_MODE_LINE | Features::BUFFER_BINDING_ARRAY | (adapter.features() & Features::TIMESTAMP_QUERY),
                    required_limits: Limits::default(),
                    memory_hints: Default::default(),
                },
                None,
            )
            .block_on()
            .expect("Failed to create wgpu device");

        let device = Arc::new(device);
        let queue = Arc::new(queue);
        let adapter = Arc::new(adapter);

        let capture_texture = Arc::new(device.create_texture(&TextureDescriptor {
            label: Some("capture_texture"),
            size: Extent3d {
                width: CAPTURE_WIDTH,
                height: CAPTURE_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: self.surface_format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
            view_formats: &[],
        }));

        let readback = ReadbackBuffers::new(device.clone(), CAPTURE_WIDTH, CAPTURE_HEIGHT);

        self.services = Some(Box::new(Services {
            assets: self.assets.as_mut() as *mut AssetPipeline,
            logger: self.logger.as_mut() as *mut Logger,
            gpu: Gpu {
                device: Arc::as_ptr(&device) as *const (),
                queue: Arc::as_ptr(&queue) as *const (),
                capture_texture: Arc::as_ptr(&capture_texture) as *const (),
                capture_width: CAPTURE_WIDTH,
                capture_height: CAPTURE_HEIGHT,
            },
            fixed_delta_time: 0.0,
        }));

        // only the game's own copy of curio_core gets this Services (through curio_init); the
        // editor's copy belongs to the preview runner, whose engine shares this process
        GAME_LOGGER.store(self.logger.as_mut() as *mut Logger, Ordering::SeqCst);
        self.preview = Some(PreviewRunner::new(device.clone(), queue.clone()));

        self.device = Some(device);
        self.queue = Some(queue);
        self.adapter = Some(adapter);
        self.capture_texture = Some(capture_texture);
        self.readback = Some(readback);
    }

    // ── Main loop ────────────────────────────────────────────────────────────

    pub fn run(mut self) {
        lock_process_memory();
        self.setup_gpu();

        let frame_duration = Duration::from_micros(16_667); // ~60fps
                                                            // None while not playing, so a pause is not measured as one slow frame
        let mut last_frame: Option<Instant> = None;

        loop {
            let frame_start = Instant::now();

            self.process_messages();

            let playing = matches!(self.state, RunnerState::Playing);
            if let Some(last) = std::mem::replace(&mut last_frame, playing.then_some(frame_start)).filter(|_| playing) {
                let mut shared_data = SHARED_DATA.lock();
                shared_data
                    .frame_intervals
                    .push_back((frame_start - last).as_secs_f64());
                while shared_data.frame_intervals.len() > INTERVAL_HISTORY_LEN {
                    shared_data.frame_intervals.pop_front();
                }
            }
            if playing {
                if let Some(x) = self.loaded_app.as_mut() {
                    x.app_instance.curio.update();
                }
                self.render_frame();
            }
            let previewing = self.preview.as_ref().is_some_and(|p| p.is_shown());
            if let Some(preview) = self.preview.as_mut() {
                preview.step();
            }
            if !playing && !previewing {
                std::thread::sleep(Duration::from_millis(16));
                continue;
            }

            let elapsed = frame_start.elapsed();
            if elapsed < frame_duration {
                std::thread::sleep(frame_duration - elapsed);
            }
        }
    }

    // ── Per-frame render ─────────────────────────────────────────────────────

    fn render_frame(&mut self) {
        let (Some(loaded_app), Some(services), Some(capture_texture), Some(readback)) = (self.loaded_app.as_mut(), &self.services, &self.capture_texture, self.readback.as_mut()) else {
            return;
        };

        let device = services.gpu.device();
        let queue = services.gpu.queue();

        // Collect previous frame (blocks until GPU done).
        readback.blocking_collect_and_push(capture_texture.width(), capture_texture.height());

        // Render frame N.
        let output_view = capture_texture.create_view(&TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("curio_frame_encoder") });

        loaded_app
            .app_instance
            .curio
            .render(capture_texture, &output_view, &mut encoder);

        record_readback(&mut encoder, capture_texture, &readback.write_buf);

        queue.submit(std::iter::once(encoder.finish()));
        readback.kick_map();
        loaded_app.app_instance.curio.render_submitted();

        let mut shared_data = SHARED_DATA.lock();
        // shared_data.forms = loaded_app.app_instance.curio.context_snapshot();
        shared_data.plugin = loaded_app
            .app_instance
            .curio
            .serializable()
            .plugin_group_state;
        shared_data.profile = loaded_app.app_instance.curio.profile();
        let profile = shared_data.profile.clone();
        shared_data.profile_history.push_back(profile);
        while shared_data.profile_history.len() > PROFILE_HISTORY_LEN {
            shared_data.profile_history.pop_front();
        }
    }

    // ── Message dispatch ─────────────────────────────────────────────────────

    fn process_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                GameMessage::Start => {
                    let project = self.project.lock().clone();
                    let services_ptr = self.services.as_deref().unwrap() as *const Services;
                    // the last game goes first: loading unmaps the library its code is in
                    self.loaded_app = None;
                    let loaded = project
                        .library()
                        .and_then(|library| load_curio(&library, services_ptr));
                    let loaded_curio = match loaded {
                        Ok(loaded) => loaded,
                        Err(e) => {
                            self.state = RunnerState::Stopped;
                            SHARED_DATA.lock().load_error = Some(format!("The game could not be loaded: {e}"));
                            continue;
                        }
                    };
                    let mut app_instance = AppInstance::new(loaded_curio);
                    app_instance.app_instance.curio.window_opened();
                    self.loaded_app = Some(app_instance);
                    self.state = RunnerState::Playing;
                }

                GameMessage::Pause => self.state = RunnerState::Paused,
                GameMessage::Resume => self.state = RunnerState::Playing,

                GameMessage::Stop => {
                    if let Some(app) = self.loaded_app.take() {
                        drop(app);
                    }
                    let mut shared_data = SHARED_DATA.lock();
                    shared_data.profile = FrameProfile::default();
                    shared_data.profile_history.clear();
                    shared_data.frame_intervals.clear();
                    shared_data.editable = None;
                    drop(shared_data);
                    if let Some(rb) = self.readback.as_mut() {
                        rb.reset();
                    }
                    self.state = RunnerState::Stopped;
                }

                GameMessage::Resize(w, h) => self.resize_capture(w, h),

                GameMessage::Inspect(target) => {
                    if let Some(app) = self.loaded_app.as_ref() {
                        let curio = &app.app_instance.curio;
                        let fields = guarded("looking for fields to edit", || curio.editable_fields(&target)).unwrap_or_default();
                        SHARED_DATA.lock().editable = Some((target, fields));
                    }
                }

                GameMessage::Edit(edit) => {
                    if let Some(app) = self.loaded_app.as_mut() {
                        let curio = &mut app.app_instance.curio;
                        guarded("changing a field", || curio.edit_field(&edit));
                        // a paused game draws no frames to report from
                        if matches!(self.state, RunnerState::Paused) {
                            let state = curio.serializable().plugin_group_state;
                            SHARED_DATA.lock().plugin = state;
                        }
                    }
                }

                GameMessage::Input(event) => {
                    if let Some(app) = self.loaded_app.as_mut() {
                        app.forward_input(event);
                    }
                }
            }
        }
    }

    // ── Resize ───────────────────────────────────────────────────────────────

    fn resize_capture(&mut self, w: u32, h: u32) {
        let Some(device) = &self.device else { return };

        let capture_texture = Arc::new(device.create_texture(&TextureDescriptor {
            label: Some("capture_texture"),
            size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: self.surface_format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
            view_formats: &[],
        }));

        if let Some(services) = &mut self.services {
            services.gpu.capture_texture = Arc::as_ptr(&capture_texture) as *const ();
            services.gpu.capture_width = w;
            services.gpu.capture_height = h;
        }

        self.readback = Some(ReadbackBuffers::new(device.clone(), w, h));
        self.capture_texture = Some(capture_texture);
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Plugin loading
// ─────────────────────────────────────────────────────────────────────────────

type InitCurioFn = unsafe extern "C" fn(gpu: *const Services) -> *mut Curio;
type PeekCurioFn = unsafe extern "C" fn() -> *mut Vec<ComponentState>;

pub fn peek_curio(folder: &Path) -> Box<Vec<ComponentState>> {
    let entries = std::fs::read_dir(folder).expect("plugins folder not found");
    for entry in entries.flatten() {
        let path = entry.path();
        if let Err(e) = load_library(&path) {
            eprintln!("load_library failed for {:?}: {}", path, e);
            continue;
        }
        let lib = plugin_loader::library_slot().lock().unwrap();
        let Some(lib) = lib.as_ref() else { continue };
        let curio = unsafe {
            let f: Symbol<PeekCurioFn> = if let Ok(f) = lib.get(b"curio_peek") { f } else { continue };
            let raw = f();
            if raw.is_null() {
                continue;
            }
            Box::from_raw(raw)
        };
        return curio;
    }
    panic!("No curio plugin found");
}

/// Runs a game's own setters, which may panic on a value they did not expect. That ends the edit and not the runner thread.
fn guarded<T>(what: &str, run: impl FnOnce() -> T) -> Option<T> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
    if result.is_err() {
        PREVIEW_LOG
            .lock()
            .push(format!("[ERROR]: the game panicked while {what}"));
    }
    result.ok()
}

/// Runs the `curio_init` of the game in `library`.
pub fn load_curio(library: &Path, services: *const Services) -> Result<LoadedCurio, String> {
    load_library(library).map_err(|e| format!("{}: {e}", library.display()))?;
    let slot = plugin_loader::library_slot().lock().unwrap();
    let lib = slot
        .as_ref()
        .ok_or_else(|| "the library was unloaded".to_string())?;
    type StampFn = unsafe extern "C" fn() -> u64;
    let stamp = unsafe { lib.get::<StampFn>(b"curio_engine_stamp").map(|f| f()).ok() };
    if stamp != Some(curio_core::engine_stamp()) {
        let editor = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap_or(Path::new("?"));
        return Err(format!(
            "it was built with a different version of the engine. This editor was built from {}: point the engine paths in the game's Cargo.toml there, or build the editor from the engine the game uses",
            editor.display()
        ));
    }
    // a game that panics while starting must not take the editor down with it
    let started = unsafe {
        let init: Symbol<InitCurioFn> = lib
            .get(b"curio_init")
            .map_err(|_| "it has no function marked #[curio_entry]".to_string())?;
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| init(services)))
    };
    let raw = started.map_err(|payload| {
        let message = payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "panic with no message".to_string());
        format!("it panicked while starting: {message}")
    })?;
    if raw.is_null() {
        return Err("curio_init returned nothing".to_string());
    }
    let curio = unsafe { Box::from_raw(raw) };
    eprintln!("loaded: {}", curio.identity.name);
    Ok(LoadedCurio { curio })
}
