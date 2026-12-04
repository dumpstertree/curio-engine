use crate::preview::PreviewUiBox;
use once_cell::sync::Lazy;
use parking_lot::Mutex;

/// What the preview runner found out about the scene it shows. Written by the runner thread, read by the UI.
#[derive(Clone, Default)]
pub struct PreviewReport {
    /// the `PreviewRequest::generation` this describes
    pub generation: u64,
    /// false while that generation is still being spawned
    pub ready: bool,
    /// why the scene could not be shown, if it could not
    pub error: Option<String>,
    /// a scene whose spawn or frame panicked is not spawned again, so the engine is not rebuilt every frame
    pub failed: Option<(u64, u64)>,
    /// set when the runner has no GPU at all
    pub gpu_error: Option<String>,
    pub mesh_count: usize,
    pub triangle_count: usize,
    pub animations: Vec<String>,
    pub animation: String,
    pub bone_count: usize,
    pub slot_count: usize,
    /// world-space box around what was spawned, for framing the camera
    pub bounds: Option<([f32; 3], [f32; 3])>,
    pub ui_boxes: Vec<PreviewUiBox>,
    /// the ui pixel space `ui_boxes` are in
    pub viewport: [f32; 2],
}

pub static PREVIEW_REPORT: Lazy<Mutex<PreviewReport>> = Lazy::new(|| Mutex::new(PreviewReport::default()));

/// The preview engine's warnings and errors, for the editor console.
pub static PREVIEW_LOG: Lazy<Mutex<Vec<String>>> = Lazy::new(|| Mutex::new(Vec::new()));
