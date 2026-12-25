use crate::{DrawnVegetation, GpuTexture, MeshData};
use std::sync::Arc;

/// A mesh somewhere in the scene.
#[derive(Clone)]
pub struct DrawnMesh {
    /// Which of the objects given to `FacetRenderer::draw` it belongs to: a click on the mesh selects that one.
    pub object: usize,
    /// Keep it between frames: the editor uploads a new `Arc` again.
    pub mesh: Arc<MeshData>,
    /// From the mesh's own space to the world, in columns.
    pub matrix: [[f32; 4]; 4],
    /// Linear colour, multiplied with the texture.
    pub tint: [f32; 4],
    /// White without one.
    pub texture: Option<GpuTexture>,
    /// Off shows the plain colours, without light.
    pub lit: bool,
    /// For leaves and the like, drawn from both sides with the engine's vegetation shader. Keep it between frames too.
    pub vegetation: Option<Arc<DrawnVegetation>>,
}
