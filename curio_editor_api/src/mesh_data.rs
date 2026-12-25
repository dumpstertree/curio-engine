use crate::Vertex;

/// A mesh as plain data. Three `indices` make a triangle, counter-clockwise from its front; its back is not drawn, unless it
/// is vegetation.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
