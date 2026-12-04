use crate::preview::PreviewScene;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::time::{Duration, Instant};

/// What the UI wants the preview runner to show this frame. Written by the UI thread, read by the runner and `PreviewStage`.
#[derive(Clone)]
pub struct PreviewRequest {
    pub project_root: String,
    pub scene: PreviewScene,
    /// bumped whenever `scene` changes, so the stage respawns
    pub generation: u64,
    /// bumped to reread every asset from disk
    pub asset_epoch: u64,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    /// capture size in physical pixels
    pub width: u32,
    pub height: u32,
    shown_at: Option<Instant>,
}

pub static PREVIEW_REQUEST: Lazy<Mutex<PreviewRequest>> = Lazy::new(|| Mutex::new(PreviewRequest::new()));

impl PreviewRequest {
    fn new() -> PreviewRequest {
        PreviewRequest {
            project_root: String::new(),
            scene: PreviewScene::Empty,
            generation: 0,
            asset_epoch: 0,
            eye: [0.0, 0.0, 5.0],
            target: [0.0; 3],
            width: 1,
            height: 1,
            shown_at: None,
        }
    }
    pub fn set_scene(&mut self, scene: PreviewScene) {
        if self.scene != scene {
            self.scene = scene;
            self.generation += 1;
        }
    }
    pub fn reload_assets(&mut self) {
        self.asset_epoch += 1;
    }
    /// Called each frame a preview is on screen; the runner idles once this stops.
    pub fn mark_shown(&mut self) {
        self.shown_at = Some(Instant::now());
    }
    pub fn is_shown(&self) -> bool {
        self.shown_at
            .is_some_and(|at| at.elapsed() < Duration::from_millis(250))
    }
}
