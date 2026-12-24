//! The editor's single source of truth. This replaces three things from the
//! Tauri build at once: the Rust-side `EditorState`, the `store.ts` Zustand
//! store, and most of `commands.rs` (everything that isn't file I/O) — since
//! there's no IPC boundary anymore, "call a command" and "call a method"
//! are the same thing.

use crate::build::{BuildMessage, BuildProgress, CargoReader};
use crate::design::DesignState;
use crate::dock_tab::DockTab;
use crate::export::ExportState;
use crate::frame_stats::FrameStats;
use crate::fs_ops;
use crate::git::GitState;
use crate::leave::Leave;
use crate::log_level::LogLevel;
use crate::log_line::LogLine;
use crate::new_project::engine_root;
use crate::pane::Pane;
use crate::panels::text_view::TextView;
use crate::plugins::PluginHost;
use crate::png_viewer::PngPreview;
use crate::prefab_state::PrefabState;
use crate::preview::{PreviewScene, PreviewView, PREVIEW_LOG, PREVIEW_REPORT, PREVIEW_REQUEST};
use crate::runner::capture::{Frame, CAPTURE_HEIGHT, CAPTURE_WIDTH};
use crate::runner::{GameMessage, GameRunner, InputEvent, SHARED_DATA};
use crate::screenshot;
use crate::start_state::StartState;
use crate::text::TextFiles;
use crate::theme;

use egui_wgpu::RenderState;

use curio_core::{EditTarget, EditableField, FieldEdit, FrameProfile, GpuProfile, ObjectState, PluginGroupState, Project, Severity};

use std::{
    collections::{HashSet, VecDeque},
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use parking_lot::Mutex;

// ─────────────────────────────────────────────────────────────────────────────
// Small enums
// ─────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileStatus {
    Idle,
    Compiling,
    Success,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopTab {
    Play,
    Asset,
    Input,
}

fn timestamp() -> String {
    // No time-formatting crate pulled in for this — good enough for the
    // console overlay; swap for `time`/`chrono` if wall-clock display
    // formatting needs to change.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() % 86_400;
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
}

// ─────────────────────────────────────────────────────────────────────────────
// Compile plumbing (was a pair of global statics in commands.rs)
// ─────────────────────────────────────────────────────────────────────────────

struct CompileHandle {
    status: Mutex<CompileStatus>,
    child: Mutex<Option<Child>>,
    // What cargo printed, for the console. The engine's logger is no use here: the console reads the game's copy of it.
    output: Mutex<Vec<BuildMessage>>,
    progress: Mutex<BuildProgress>,
    // Bumped by every spawn and cancel, so a build thread can tell it was cancelled before storing its child.
    generation: AtomicU64,
}

impl Default for CompileHandle {
    fn default() -> Self {
        Self {
            status: Mutex::new(CompileStatus::Idle),
            child: Mutex::new(None),
            output: Mutex::new(Vec::new()),
            progress: Mutex::new(BuildProgress::default()),
            generation: AtomicU64::new(0),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// EditorState
// ─────────────────────────────────────────────────────────────────────────────

pub struct EditorState {
    pub active_tab: TopTab,

    pub mode: EditorMode,
    pub compile_status: CompileStatus,
    compile: Arc<CompileHandle>,
    build_started: Option<Instant>,

    pub logs: VecDeque<LogLine>,
    pub unread_logs: usize,
    pub dock: Option<DockTab>,
    pub focused: Pane,
    /// The size the game renders at.
    pub resolution: (u32, u32),
    pub stats: FrameStats,
    /// Shown in the viewport while no game runs, rebuilt when its size changes.
    pub idle_texture: Option<eframe::egui::TextureHandle>,
    log_polling: bool,

    // holds the shown profile still so its numbers can be read
    pub profiler_frozen: bool,
    pub profile: FrameProfile,
    pub profile_history: Vec<f64>,
    // shows the slowest kept frame instead of the latest, so a rare spike can be read
    pub profiler_show_slowest: bool,
    pub slowest_profile: FrameProfile,
    // index of the slowest frame in profile_history, for highlighting its bar
    pub slowest_index: Option<usize>,
    // GPU pass times arrive a frame or more late, so each shown frame gets the newest measured at or before it
    pub gpu_profile: Option<GpuProfile>,
    pub slowest_gpu_profile: Option<GpuProfile>,

    pub project: Arc<Mutex<Project>>,
    pub project_path: String,

    pub tab_group_state: Option<PluginGroupState>,
    pub selected_instance: String,
    pub active_left_tab: usize,

    /// `ObjectState::id` of the object in the inspector.
    pub selected_object: Option<String>,
    // which of its fields the game takes edits for, once it has answered
    editable: Vec<EditableField>,
    // what the game was last asked about: the object, and the fields it had
    inspected: Option<(EditTarget, String)>,
    pub expanded_nodes: HashSet<String>,

    game_tx: Option<mpsc::Sender<GameMessage>>,
    game_thread: Option<JoinHandle<()>>,
    runner_started: AtomicBool,

    /// Persistent egui texture the live game frame gets uploaded into each
    /// repaint (see `center_panel.rs::game_texture` and
    /// `runner/capture.rs`). Kept across frames and just `.set()` in place
    /// rather than recreated, to avoid texture-handle churn.
    pub game_texture_handle: Option<eframe::egui::TextureHandle>,

    pub asset: crate::asset_state::AssetState,
    pub design: DesignState,
    pub plugins: PluginHost,
    pub export: ExportState,
    /// The text files the Asset tab has open.
    pub files: TextFiles,
    pub text_view: TextView,
    /// Waits for an answer about unsaved changes.
    pub leave: Option<Leave>,
    pub input: crate::input_state::InputState,
    pub start: StartState,
    pub git: GitState,
    /// The game's newest frame, for a screenshot.
    pub last_frame: Option<Frame>,
    pub screenshot_at: Option<Instant>,
    saving: Option<mpsc::Receiver<Result<String, String>>>,
    // shown in the status bar for a few seconds
    notice: Option<(String, eframe::egui::Color32, Instant)>,
    /// The modifier keys the running game was last told about.
    pub sent_modifiers: eframe::egui::Modifiers,

    // PNG previews are loaded lazily when selected and kept until another PNG is
    pub png_preview: Option<PngPreview>,
    pub png_preview_error: Option<String>,

    /// The 3D view of assets and compositions, drawn from what plugins make of them or by the preview engine on the runner thread
    pub preview: PreviewView,
    /// The file a plugin last showed in 3D, with how many meshes and triangles it has.
    pub drawn_asset: Option<(String, usize, usize)>,
    /// the `.anim` being previewed and the animation picked for it (empty: its first)
    pub spine_animation: (String, String),

    pub prefab: PrefabState,
    /// What the editor draws its window with; None when it runs without a GPU.
    gpu: Option<RenderState>,
}

impl EditorState {
    pub fn new(project: Project, gpu: Option<RenderState>) -> Self {
        let project_path = project.project_path.clone();
        let input = crate::input_state::InputState::new(&project_path);
        let git = GitState::new(&project_path);
        let keys = curio_core::File::join_path(&curio_core::File::get_editor_path(), "design_keys.yaml");
        let design = DesignState::new(&project_path, Path::new(&keys));
        let settings = curio_core::File::get_editor_path();
        let plugins = PluginHost::new(&project_path, engine_root().ok(), Path::new(&settings), gpu.clone());
        Self {
            active_tab: TopTab::Play,
            mode: EditorMode::Stopped,
            compile_status: CompileStatus::Idle,
            compile: Arc::new(CompileHandle::default()),
            build_started: None,
            logs: VecDeque::new(),
            unread_logs: 0,
            dock: None,
            focused: Pane::Center,
            resolution: (CAPTURE_WIDTH, CAPTURE_HEIGHT),
            stats: FrameStats::new(),
            idle_texture: None,
            log_polling: false,
            profiler_frozen: false,
            profile: FrameProfile::default(),
            profile_history: vec![],
            profiler_show_slowest: false,
            slowest_profile: FrameProfile::default(),
            gpu_profile: None,
            slowest_gpu_profile: None,
            slowest_index: None,
            project: Arc::new(Mutex::new(project)),
            project_path,
            tab_group_state: None,
            selected_instance: String::new(),
            active_left_tab: 0,
            selected_object: None,
            editable: vec![],
            inspected: None,
            expanded_nodes: HashSet::new(),
            game_tx: None,
            game_thread: None,
            runner_started: AtomicBool::new(false),
            game_texture_handle: None,
            asset: crate::asset_state::AssetState::new(),
            design,
            plugins,
            export: ExportState::default(),
            files: TextFiles::default(),
            text_view: TextView::default(),
            leave: None,
            input,
            start: StartState::new(),
            git,
            last_frame: None,
            screenshot_at: None,
            saving: None,
            notice: None,
            sent_modifiers: eframe::egui::Modifiers::NONE,
            png_preview: None,
            png_preview_error: None,
            preview: PreviewView::new(gpu.clone()),
            drawn_asset: None,
            spine_animation: (String::new(), String::new()),
            prefab: PrefabState::new(),
            gpu,
        }
    }

    // ── Project ──────────────────────────────────────────────────────────────

    pub fn has_project(&self) -> bool {
        !self.project_path.is_empty()
    }

    /// Opens the project at `path`, a folder or `.proj` file, in place of the open one. On failure the start screen says why.
    pub fn open_path(&mut self, path: &Path) {
        // games read and write files relative to the working directory, and expect it to be their own folder
        let opened = Project::open(path).and_then(|project| {
            std::env::set_current_dir(&project.project_path).map_err(|e| format!("{}: {e}", project.project_path))?;
            Ok(project)
        });
        match opened {
            Ok(project) => {
                self.replace_project(project);
                self.start.shown = false;
                let name = self.project.lock().name.clone();
                self.start.recent.add(&name, &self.project_path);
            }
            Err(e) => {
                self.start.show_open();
                self.start.path = path.to_string_lossy().to_string();
                self.start.error = Some(e);
            }
        }
    }

    /// Does what would lose unsaved changes, or asks about them first.
    pub fn leave(&mut self, ctx: &eframe::egui::Context, leave: Leave) {
        if !self.files.unsaved().is_empty() {
            self.leave = Some(leave);
            return;
        }
        match leave {
            Leave::Open(path) => self.open_path(&path),
            Leave::Close => self.close_project(),
            Leave::Quit => ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close),
        }
    }

    pub fn close_project(&mut self) {
        self.replace_project(Project::default());
    }

    /// Starts over with nothing of the last project left, keeping only the runner thread, which owns the GPU and lives as long as the editor.
    fn replace_project(&mut self, project: Project) {
        self.stop();
        let mut fresh = EditorState::new(project.clone(), self.gpu.clone());
        std::mem::swap(&mut fresh.game_tx, &mut self.game_tx);
        std::mem::swap(&mut fresh.game_thread, &mut self.game_thread);
        std::mem::swap(&mut fresh.runner_started, &mut self.runner_started);
        fresh.project = self.project.clone();
        *fresh.project.lock() = project;
        fresh.set_resolution(self.resolution);
        *self = fresh;
        PREVIEW_REQUEST.lock().reload_assets();
    }

    /// Whether git may replace the project's files: not while a game runs or is being built from them.
    pub fn can_change_files(&self) -> bool {
        self.mode == EditorMode::Stopped && self.compile_status != CompileStatus::Compiling && !self.design.is_fetching() && !self.export.is_running()
    }

    pub fn tick_git(&mut self, ctx: &eframe::egui::Context) {
        let focused = ctx.input(|i| i.focused);
        if self.git.tick(focused) {
            self.reload_project();
        }
        if let Some(wait) = self.git.next_tick() {
            ctx.request_repaint_after(wait);
        }
    }

    /// Reads everything again after git changed the files. What was loaded before must not be saved over them,
    /// except unsaved text, which notices by itself that its file changed.
    fn reload_project(&mut self) {
        let git = std::mem::take(&mut self.git);
        let files = std::mem::take(&mut self.files);
        let plugins = std::mem::replace(&mut self.plugins, PluginHost::new("", None, Path::new(""), None));
        let export = std::mem::take(&mut self.export);
        let window_open = self.design.window_open;
        let selected = self
            .asset
            .selected_path
            .take()
            .filter(|path| Path::new(path).exists());
        let (tab, dock) = (self.active_tab, self.dock);
        let folder = self.project_path.clone();
        self.open_path(Path::new(&folder));
        self.git = git;
        self.files = files;
        self.export = export;
        // their code may be among what changed
        self.plugins = plugins;
        self.plugins.reload();
        self.design.window_open = window_open;
        self.asset.selected_path = selected;
        self.active_tab = tab;
        self.dock = dock;
    }

    // ── Plugins ──────────────────────────────────────────────────────────────

    pub fn tick_plugins(&mut self, ctx: &eframe::egui::Context) {
        let built = self.plugins.tick();
        for (plugin, severity, text) in self.plugins.drain_logs() {
            let (level, name) = if severity == Severity::Error { (LogLevel::Error, "ERROR") } else { (LogLevel::Warn, "WARN") };
            self.push_entry(level, format!("[{name}]: {plugin}: {text}"));
        }
        if self.plugins.is_building() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if !built {
            return;
        }
        let failed = self.plugins.failed();
        for (plugin, error) in &failed {
            self.push_entry(LogLevel::Error, format!("[ERROR]: editor plugin {plugin}: {error}"));
        }
        if failed.is_empty() && self.plugins.names().is_empty() {
            return;
        }
        self.notice = Some(match failed.len() {
            0 => (format!("Plugins loaded: {}", self.plugins.names().join(", ")), theme::ACCENT, Instant::now()),
            1 => ("An editor plugin could not be loaded: see the console".to_string(), theme::RED, Instant::now()),
            n => (format!("{n} editor plugins could not be loaded: see the console"), theme::RED, Instant::now()),
        });
    }

    // ── Designs ──────────────────────────────────────────────────────────────

    /// Fetches one linked design by its key, or all of them.
    pub fn fetch_designs(&mut self, only: Option<&str>) {
        let busy = if self.compile_status == CompileStatus::Compiling {
            "Designs cannot be fetched while the game is being built"
        } else if self.git.is_changing_files() {
            "Designs cannot be fetched while git changes the files"
        } else {
            self.design.fetch(only);
            return;
        };
        self.notice = Some((busy.to_string(), theme::CREAM, Instant::now()));
    }

    pub fn tick_designs(&mut self, ctx: &eframe::egui::Context) {
        self.design.sync();
        if self.design.is_fetching() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let Some((text, failed)) = self.design.poll() else { return };
        self.notice = Some((text, if failed { theme::RED } else { theme::ACCENT }, Instant::now()));
        self.show_changed_assets();
    }

    /// Unlinks a design. Its compositions stay, and can be edited from then on.
    pub fn unlink_design(&mut self, key: &str) {
        self.design.remove(key);
        self.show_changed_assets();
    }

    /// Takes in assets that something other than the asset tree wrote.
    fn show_changed_assets(&mut self) {
        let project = self.project_path.clone();
        if let Err(e) = fs_ops::rebuild_manifest(&project) {
            self.notice = Some((format!("asset.manifest could not be written: {e}"), theme::RED, Instant::now()));
        }
        self.asset.refresh_all(&project);
        self.png_preview = None;
        self.prefab.reload(&project);
        self.plugins.forget_assets();
    }

    // ── Export ───────────────────────────────────────────────────────────────

    pub fn start_export(&mut self) {
        let busy = if self.git.is_changing_files() {
            Some("The game cannot be exported while git changes the files")
        } else if self.design.is_fetching() {
            Some("The game cannot be exported while designs are fetched")
        } else {
            None
        };
        if let Some(busy) = busy {
            self.notice = Some((busy.to_string(), theme::CREAM, Instant::now()));
            return;
        }
        let project = self.project.lock().clone();
        self.export.start(&project);
    }

    pub fn tick_export(&mut self, ctx: &eframe::egui::Context) {
        let ended = self.export.poll();
        if self.export.is_running() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        for message in std::mem::take(&mut self.export.messages) {
            self.push_entry(message.level, message.text);
        }
        if !ended {
            return;
        }
        self.notice = match &self.export.result {
            Some(Ok(_)) => Some(("The game was exported".to_string(), theme::ACCENT, Instant::now())),
            Some(Err(_)) => Some(("The game was not exported".to_string(), theme::RED, Instant::now())),
            None => None,
        };
        if let Some(Err(e)) = &self.export.result {
            self.push_entry(LogLevel::Error, format!("[ERROR]: export: {e}"));
        }
    }

    // ── Screenshots ──────────────────────────────────────────────────────────

    /// Saves the game's last frame into the project and puts it on the clipboard.
    pub fn take_screenshot(&mut self, ctx: &eframe::egui::Context) {
        let Some(frame) = &mut self.last_frame else { return };
        screenshot::make_opaque(frame);
        ctx.copy_image(eframe::egui::ColorImage::from_rgba_unmultiplied([frame.width as usize, frame.height as usize], &frame.rgba));
        let frame = Frame {
            width: frame.width,
            height: frame.height,
            rgba: frame.rgba.clone(),
        };
        self.screenshot_at = Some(Instant::now());
        let project = self.project_path.clone();
        let (tx, rx) = mpsc::channel();
        self.saving = Some(rx);
        std::thread::spawn(move || tx.send(screenshot::save(&project, frame)).ok());
    }

    fn poll_screenshot(&mut self) {
        let Some(saved) = self.saving.as_ref().and_then(|rx| rx.try_recv().ok()) else { return };
        self.saving = None;
        self.notice = Some(match saved {
            Ok(file) => (format!("Saved {file}"), theme::ACCENT, Instant::now()),
            Err(e) => (format!("Screenshot not saved: {e}"), theme::RED, Instant::now()),
        });
    }

    pub fn current_notice(&self) -> Option<(&str, eframe::egui::Color32)> {
        const SHOWN: Duration = Duration::from_secs(5);
        self.notice
            .as_ref()
            .filter(|(_, _, at)| at.elapsed() < SHOWN)
            .map(|(text, color, _)| (text.as_str(), *color))
    }

    // ── Lifecycle ────────────────────────────────────────────────────────────

    /// Spawns the game-runner thread once. Safe to call every frame.
    pub fn ensure_runner_started(&mut self) {
        if self.runner_started.swap(true, Ordering::SeqCst) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.game_tx = Some(tx);
        let project = self.project.clone();
        self.game_thread = Some(std::thread::spawn(move || {
            GameRunner::new(rx, project).run();
        }));
    }

    /// Is the preview engine showing `path` (an `.anim`) as of its last report?
    pub fn preview_is_showing(&self, path: &str) -> bool {
        let request = PREVIEW_REQUEST.lock();
        let uri = match &request.scene {
            PreviewScene::Spine { uri, .. } => uri,
            _ => return false,
        };
        path.ends_with(&format!("/{uri}")) && PREVIEW_REPORT.lock().generation == request.generation
    }

    pub fn ensure_png_preview(&mut self, ctx: &eframe::egui::Context, path: &str) {
        if self.png_preview.as_ref().map(|p| p.path.as_str()) == Some(path) {
            return;
        }
        self.png_preview = None;
        self.png_preview_error = None;

        match crate::fs_ops::read_file_bytes(path) {
            Ok(bytes) => match PngPreview::load(ctx, path.to_string(), &bytes) {
                Ok(preview) => self.png_preview = Some(preview),
                Err(e) => self.png_preview_error = Some(e),
            },
            Err(e) => self.png_preview_error = Some(format!("Failed to read file: {e}")),
        }
    }

    fn send(&self, msg: GameMessage) {
        if let Some(tx) = &self.game_tx {
            tx.send(msg).ok();
        }
    }

    /// Forwards a pointer/keyboard event from the viewport widget to the
    /// running game — mirrors `api.sendInput` / `ViewportCanvas`'s
    /// onPointerMove/onKeyDown handlers from the Tauri build.
    pub fn send_input(&self, event: InputEvent) {
        if self.mode != EditorMode::Playing {
            return;
        }
        self.send(GameMessage::Input(event));
    }

    // ── Playback ─────────────────────────────────────────────────────────────

    /// Kicks off a build, then (once it succeeds) starts the game runner.
    /// Mirrors the old store's `play()` — polling is now just "check this
    /// each frame" instead of a `setInterval`.
    pub fn play(&mut self) {
        if self.git.is_changing_files() {
            return;
        }
        let unsaved = self.files.unsaved().len();
        if unsaved > 0 {
            let files = if unsaved == 1 { "1 file is".to_string() } else { format!("{unsaved} files are") };
            self.notice = Some((format!("{files} not saved, so the game gets the last saved version"), theme::CREAM, Instant::now()));
        }
        self.compile_status = CompileStatus::Compiling;
        self.clear_logs();
        self.log_polling = true;
        self.spawn_compile();
    }

    pub fn stop(&mut self) {
        if *self.compile.status.lock() == CompileStatus::Compiling {
            self.cancel_compile();
        }
        self.send(GameMessage::Stop);
        self.log_polling = false;
        self.mode = EditorMode::Stopped;
        self.compile_status = CompileStatus::Idle;
        self.clear_logs();
        self.game_texture_handle = None;
        self.last_frame = None;
        // Left panel (object tree), inspector, and the status bar's object/
        // instance counts all key off `tab_group_state` — clearing it (and
        // the selection state that pointed into it) is what makes them go
        // empty on stop instead of showing the last frame's data. Paired
        // with the `mode != Stopped` guard in `refresh_tab_group`'s caller
        // below, so it doesn't immediately get refilled with stale data
        // still sitting in `SHARED_DATA` from the run that just ended.
        self.tab_group_state = None;
        self.stats = FrameStats::new();
        self.profile = FrameProfile::default();
        self.profile_history.clear();
        self.slowest_profile = FrameProfile::default();
        self.slowest_index = None;
        self.gpu_profile = None;
        self.slowest_gpu_profile = None;
        self.selected_instance.clear();
        self.active_left_tab = 0;
        self.selected_object = None;
        self.expanded_nodes.clear();
    }

    pub fn pause(&mut self) {
        match self.mode {
            EditorMode::Playing => {
                self.send(GameMessage::Pause);
                self.mode = EditorMode::Paused;
            }
            EditorMode::Paused => {
                self.send(GameMessage::Resume);
                self.mode = EditorMode::Playing;
            }
            EditorMode::Stopped => {}
        }
    }

    fn press_play_start(&mut self) {
        self.ensure_runner_started();
        self.send(GameMessage::Start);
        self.sent_modifiers = eframe::egui::Modifiers::NONE;
        self.mode = EditorMode::Playing;
    }

    // ── Per-frame tick ───────────────────────────────────────────────────────
    // Called once per egui frame from `CurioEditorApp::update`. Replaces the
    // old `setInterval`-based pollers (compile status, tab-group refresh,
    // log polling) with plain "check on every repaint" — cheap enough here
    // since everything's a `Mutex` lock, not an IPC round-trip.

    pub fn tick(&mut self) {
        self.poll_compile();
        self.poll_screenshot();
        let build_lines = std::mem::take(&mut *self.compile.output.lock());
        for message in build_lines {
            self.push_entry(message.level, message.text);
        }
        self.poll_logs();
        let load_error = SHARED_DATA.lock().load_error.take();
        if let Some(error) = load_error {
            self.stop();
            self.push_log(format!("[ERROR]: {error}"));
            self.dock = Some(DockTab::Console);
            self.unread_logs = 0;
        }
        let preview_lines = std::mem::take(&mut *PREVIEW_LOG.lock());
        for line in preview_lines {
            self.push_log(line);
        }
        if self.mode != EditorMode::Stopped {
            self.refresh_tab_group();
            self.refresh_editable();
            self.refresh_profile();
            if self.mode == EditorMode::Playing {
                self.stats.refresh();
            } else {
                self.stats.restart();
            }
        }
    }

    fn poll_compile(&mut self) {
        if self.compile_status != CompileStatus::Compiling {
            return;
        }
        let status = *self.compile.status.lock();
        match status {
            CompileStatus::Success => {
                self.press_play_start();
                self.compile_status = CompileStatus::Success;
            }
            CompileStatus::Error => {
                self.compile_status = CompileStatus::Error;
                // log polling keeps running, so the errors arrive in the console opened here
                self.dock = Some(DockTab::Console);
                self.unread_logs = 0;
            }
            _ => {}
        }
    }

    fn poll_logs(&mut self) {
        if !self.log_polling {
            return;
        }
        let logger = crate::runner::game_runner::GAME_LOGGER.load(Ordering::SeqCst);
        if logger.is_null() {
            return;
        }
        // the game thread writes this Logger unlocked, as before (b-rft2)
        for (sev, msg) in unsafe { &mut *logger }.drain() {
            let level = match sev {
                Severity::Info => "[INFO]",
                Severity::Warning => "[WARN]",
                Severity::Error => "[ERROR]",
            };
            self.push_log(format!("{level}: {msg}"));
        }
    }

    pub fn refresh_tab_group(&mut self) {
        let tab_group_state = SHARED_DATA.lock().plugin.clone();
        let mut keys: Vec<String> = tab_group_state.id_for_tabs.keys().cloned().collect();
        // a player's instance is the one on screen: changes to the host's would not be seen
        keys.sort_by_key(|key| (!key.starts_with("local peer"), key.clone()));
        let valid_key = if keys.iter().any(|k| k == &self.selected_instance) { self.selected_instance.clone() } else { keys.first().cloned().unwrap_or_default() };
        self.selected_instance = valid_key;
        self.tab_group_state = Some(tab_group_state);
    }

    fn refresh_profile(&mut self) {
        if self.dock != Some(DockTab::Profiler) || self.profiler_frozen {
            return;
        }
        let mut shared_data = SHARED_DATA.lock();
        self.profile = shared_data.profile.clone();
        self.profile_history = shared_data
            .profile_history
            .iter()
            .map(|p| p.total_micros)
            .collect();
        let slowest = shared_data
            .profile_history
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_micros.total_cmp(&b.1.total_micros));
        self.slowest_index = slowest.map(|(i, _)| i);
        self.slowest_profile = slowest.map(|(_, p)| p.clone()).unwrap_or_default();
        let history = shared_data.profile_history.make_contiguous();
        self.gpu_profile = Self::gpu_at(history, history.len());
        self.slowest_gpu_profile = self
            .slowest_index
            .and_then(|i| Self::gpu_at(history, i + 1));
    }

    // the newest measured GPU profile among the first `end` frames, else the newest unmeasured one (unavailable or waiting)
    fn gpu_at(history: &[FrameProfile], end: usize) -> Option<GpuProfile> {
        let mut reported = history[..end].iter().rev().filter_map(|p| p.gpu.as_ref());
        let newest = reported.clone().next()?;
        Some(reported.find(|g| g.is_measured()).unwrap_or(newest).clone())
    }

    // ── Logs ─────────────────────────────────────────────────────────────────

    pub fn push_log(&mut self, line: String) {
        let lower = line.to_lowercase();
        let level = if lower.contains("[error]") || lower.starts_with("error") || lower.contains("error:") || lower.contains("panicked") {
            LogLevel::Error
        } else if lower.contains("[warn]") || lower.starts_with("warning") || lower.contains("warning:") {
            LogLevel::Warn
        } else {
            LogLevel::Info
        };

        self.push_entry(level, line);
    }

    fn push_entry(&mut self, level: LogLevel, message: String) {
        self.logs
            .push_back(LogLine::new(level, message, timestamp()));
        while self.logs.len() > 500 {
            self.logs.pop_front();
        }
        if self.dock != Some(DockTab::Console) {
            self.unread_logs += 1;
        }
    }

    pub fn clear_logs(&mut self) {
        self.logs.clear();
        self.unread_logs = 0;
    }

    /// Opens the dock on `tab`, or closes it when it already shows that.
    pub fn toggle_dock(&mut self, tab: DockTab) {
        self.dock = if self.dock == Some(tab) { None } else { Some(tab) };
        if self.dock == Some(DockTab::Console) {
            self.unread_logs = 0;
        }
    }

    pub fn set_resolution(&mut self, resolution: (u32, u32)) {
        self.resolution = resolution;
        self.send(GameMessage::Resize(resolution.0, resolution.1));
    }

    /// How far the running build is, and for how long it has been going.
    pub fn build_progress(&self) -> (BuildProgress, Duration) {
        (self.compile.progress.lock().clone(), self.build_started.map_or(Duration::ZERO, |at| at.elapsed()))
    }

    // ── Compile process management ──────────────────────────────────────────

    fn spawn_compile(&mut self) {
        let project = self.project.lock().clone();
        *self.compile.status.lock() = CompileStatus::Compiling;
        self.compile.output.lock().clear();
        *self.compile.progress.lock() = BuildProgress::default();
        self.build_started = Some(Instant::now());
        *self.compile.child.lock() = None;

        let generation = self.compile.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let handle = self.compile.clone();
        std::thread::spawn(move || {
            let mut command = Command::new("cargo");
            command.arg("build");
            for arg in &project.build_args {
                command.arg(arg);
            }
            // the compiler then sends each message whole; a project that asks for another format gets that one
            if !project
                .build_args
                .iter()
                .any(|arg| arg.starts_with("--message-format"))
            {
                command.arg("--message-format=json");
            }
            command
                .current_dir(&project.project_path)
                // cargo leaves its progress bar out when it does not write to a terminal
                .env("CARGO_TERM_PROGRESS_WHEN", "always")
                .env("CARGO_TERM_PROGRESS_WIDTH", "100")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            let mut child = match command.spawn() {
                Ok(c) => c,
                Err(e) => {
                    handle
                        .output
                        .lock()
                        .push(BuildMessage::new(LogLevel::Error, format!("error: failed to start cargo: {e}")));
                    *handle.status.lock() = CompileStatus::Error;
                    return;
                }
            };

            // Stored before the blocking stderr read so cancel_compile can kill it mid-build.
            let pid = child.id();
            let stderr = child.stderr.take();
            let stdout = child.stdout.take();
            {
                let mut slot = handle.child.lock();
                if handle.generation.load(Ordering::SeqCst) != generation {
                    child.kill().ok();
                    child.wait().ok();
                    return;
                }
                *slot = Some(child);
            }

            // both are read at once: cargo stops when either pipe fills up
            let messages = stdout.map(|stdout| {
                let handle = handle.clone();
                std::thread::spawn(move || {
                    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                        if let Some(message) = BuildMessage::from_json(&line) {
                            handle.output.lock().push(message);
                        }
                    }
                })
            });
            if let Some(stderr) = stderr {
                read_cargo(stderr, &handle);
            }
            if let Some(messages) = messages {
                messages.join().ok();
            }

            // Poll rather than wait() so the lock is never held while cargo runs; a child that is gone or replaced means this build was cancelled.
            loop {
                {
                    let mut slot = handle.child.lock();
                    let Some(child) = slot.as_mut().filter(|c| c.id() == pid) else { return };
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            *slot = None;
                            *handle.status.lock() = if status.success() { CompileStatus::Success } else { CompileStatus::Error };
                            return;
                        }
                        Ok(None) => {}
                        Err(e) => {
                            *slot = None;
                            handle
                                .output
                                .lock()
                                .push(BuildMessage::new(LogLevel::Error, format!("error: failed to wait for cargo: {e}")));
                            *handle.status.lock() = CompileStatus::Error;
                            return;
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        });
    }

    fn cancel_compile(&mut self) {
        self.compile.generation.fetch_add(1, Ordering::SeqCst);
        if let Some(mut child) = self.compile.child.lock().take() {
            child.kill().ok();
            child.wait().ok();
        }
        *self.compile.status.lock() = CompileStatus::Idle;
    }

    // ── Object tree selection ───────────────────────────────────────────────

    pub fn selected_object(&self) -> Option<&ObjectState> {
        let id = self.selected_object.as_deref()?;
        let tabs = self
            .tab_group_state
            .as_ref()?
            .id_for_tabs
            .get(&self.selected_instance)?;
        find_object(&tabs.get(self.active_left_tab)?.objects, id)
    }

    /// The selected object's fields that can be changed.
    pub fn editable_fields(&self) -> &[EditableField] {
        &self.editable
    }

    /// Asks the game which fields of the selected object take edits, again whenever that object or its fields change.
    fn refresh_editable(&mut self) {
        let wanted = self.selected_object().map(|object| {
            let fields: Vec<&str> = object
                .components
                .iter()
                .flat_map(|c| std::iter::once(c.component_name.as_str()).chain(c.fields.iter().map(|f| f.field_name.as_str())))
                .collect();
            let target = EditTarget {
                instance: self.selected_instance.clone(),
                object: object.id.clone(),
            };
            (target, fields.join(" "))
        });
        if wanted != self.inspected {
            self.editable.clear();
            if let Some((target, _)) = &wanted {
                self.send(GameMessage::Inspect(target.clone()));
            }
            self.inspected = wanted;
        }
        let answer = SHARED_DATA.lock().editable.take();
        if let Some((target, fields)) = answer {
            if self.inspected.as_ref().is_some_and(|(x, _)| *x == target) {
                self.editable = fields;
            }
        }
    }

    pub fn edit_field(&self, object: &str, component: String, field: String, value: String) {
        let target = EditTarget {
            instance: self.selected_instance.clone(),
            object: object.to_string(),
        };
        self.send(GameMessage::Edit(FieldEdit { target, component, field, value }));
    }

    pub fn select_instance(&mut self, key: String) {
        self.selected_instance = key;
        self.active_left_tab = 0;
        self.selected_object = None;
    }

    pub fn set_active_left_tab(&mut self, idx: usize) {
        self.active_left_tab = idx;
        self.selected_object = None;
    }
}

fn read_cargo(output: impl Read, handle: &CompileHandle) {
    CargoReader::follow(output, |messages, progress| {
        if !messages.is_empty() {
            handle.output.lock().extend(messages);
        }
        if let Some(progress) = progress {
            handle.progress.lock().advance(progress);
        }
    });
}

fn find_object<'a>(objects: &'a [ObjectState], id: &str) -> Option<&'a ObjectState> {
    objects.iter().find_map(|object| {
        if object.id == id {
            return Some(object);
        }
        find_object(&object.children, id)
    })
}

// Convenience used by the asset/project pane later; kept here since it reads
// the same `Project`/working-dir data as everything else in this module.
pub fn project_facet_manifest_path(project_path: &str) -> std::path::PathBuf {
    Path::new(project_path).join("facet.manifest")
}
