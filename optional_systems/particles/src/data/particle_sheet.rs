use serde::{Deserialize, Serialize};

/// A flipbook: the texture is a grid of `columns` by `rows` frames, read left to right, top to bottom.
/// With `fps` 0 each particle's frames span its whole life; otherwise they play at `fps` and loop.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParticleSheet {
    pub columns: u32,
    pub rows: u32,
    #[serde(default)]
    pub fps: f32,
    /// Starts each particle on a random frame.
    #[serde(default)]
    pub random_start: bool,
}
impl ParticleSheet {
    pub fn frame_count(&self) -> u32 {
        (self.columns.max(1) * self.rows.max(1)).max(1)
    }
}
