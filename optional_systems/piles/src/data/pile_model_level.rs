use ext_rendering::Mesh;
use std::sync::Arc;

/// One detail level of a built pile, on the GPU.
#[derive(Clone)]
pub struct PileModelLevel {
    /// Metres from the camera it takes over at.
    pub from: f32,
    pub casts_shadows: bool,
    pub mesh: Option<Arc<Mesh>>,
}
