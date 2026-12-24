use ext_rendering::Mesh;
use std::sync::Arc;

/// One detail level of a grown plant, on the GPU.
#[derive(Clone)]
pub struct PlantModelLevel {
    /// Metres from the camera it takes over at.
    pub from: f32,
    pub casts_shadows: bool,
    pub bark: Option<Arc<Mesh>>,
    pub leaves: Option<Arc<Mesh>>,
}
