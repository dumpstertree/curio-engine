/// A corner of a `ModelMesh`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ModelVertex {
    pub position: [f32; 3],
    /// Into its triangle's picture.
    pub uv: [f32; 2],
}
