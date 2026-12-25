/// A corner of a `CoverMesh`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CoverVertex {
    /// From the corner of its tile.
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Into the cover's picture.
    pub uv: [f32; 2],
    /// What moving it later goes by: how far up its element it is (0 at the root), its stiffness, its phase, and its
    /// layer's place in the file.
    pub sway: [f32; 4],
    /// Where its element is rooted, from the corner of its tile.
    pub root: [f32; 3],
}
