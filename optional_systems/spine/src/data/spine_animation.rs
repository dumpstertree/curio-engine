use crate::SpineFrame;
use std::sync::Arc;

/// One animation baked at `SpineAnimation::FPS`, plus the box every frame fits in.
#[derive(Clone, Debug, PartialEq)]
pub struct SpineAnimation {
    frames: Vec<Arc<SpineFrame>>,
    // the union of every frame's bounds, so a fitted animation keeps one size while it plays
    bounds: Option<[f32; 4]>,
}

impl SpineAnimation {
    pub const FPS: f32 = 24.0;

    pub fn new(frames: Vec<Arc<SpineFrame>>) -> SpineAnimation {
        let mut bounds: Option<[f32; 4]> = None;
        for frame_bounds in frames.iter().filter_map(|frame| frame.bounds()) {
            bounds = Some(match bounds {
                None => frame_bounds,
                Some(b) => [b[0].min(frame_bounds[0]), b[1].min(frame_bounds[1]), b[2].max(frame_bounds[2]), b[3].max(frame_bounds[3])],
            });
        }
        SpineAnimation { frames, bounds }
    }
    pub fn frames(&self) -> &[Arc<SpineFrame>] {
        &self.frames
    }
    /// Playing time of the baked frames, in seconds.
    pub fn duration(&self) -> f32 {
        self.frames.len() as f32 / Self::FPS
    }
    /// `[min_x, min_y, max_x, max_y]` over every frame, or None when nothing is ever drawn.
    pub fn bounds(&self) -> Option<[f32; 4]> {
        self.bounds
    }
    /// The frame shown `seconds` into playback: wrapped when looping, held on the last frame otherwise.
    pub fn frame_index_for_time(&self, seconds: f32, looping: bool) -> usize {
        if self.frames.is_empty() || !seconds.is_finite() {
            return 0;
        }
        let index = (seconds.max(0.0) * Self::FPS).floor() as usize;
        if looping { index % self.frames.len() } else { index.min(self.frames.len() - 1) }
    }
    pub fn frame(&self, index: usize) -> Option<Arc<SpineFrame>> {
        self.frames.get(index).cloned()
    }
}
