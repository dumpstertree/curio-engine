use ext_rendering::Mesh;
use std::sync::Arc;

/// A tile on the GPU at one step of distance; no mesh where nothing grows.
#[derive(Clone)]
pub struct KeptTile {
    pub mesh: Option<Arc<Mesh>>,
    /// The drawing it was last in.
    pub used: u64,
}
