use ext_rendering::{Material, Mesh};
use std::sync::Arc;

// one draw: every visible instance of a mesh with a material, at first..first + count of the camera's instance buffers
pub struct MeshBatch {
    pub mesh: Arc<Mesh>,
    pub material: Arc<Material>,
    pub count: usize,
    // squared distance of the nearest instance to the camera
    pub nearest: f32,
    pub first: usize,
    pub filled: usize,
}
