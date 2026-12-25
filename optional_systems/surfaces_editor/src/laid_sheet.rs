use curio_editor_api::{GpuTexture, MeshData};
use std::sync::Arc;

/// One picture of a surface on the GPU, and the mesh that shows it.
#[derive(Clone)]
pub struct LaidSheet {
    pub mesh: Arc<MeshData>,
    pub picture: GpuTexture,
}
