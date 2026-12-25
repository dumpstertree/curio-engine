/// A corner of a `CoverMesh`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CoverVertex {
    /// From the corner of its tile.
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Into the cover's picture.
    pub uv: [f32; 2],
    /// Where its element is rooted, from the corner of its tile. It leans about this.
    pub root: [f32; 3],
    /// How far along its element it is, 0 at the root.
    pub up: f32,
    /// How far it leans in the wind, from 0 to 1: `up` for a strand, nothing for what lies.
    pub lean: f32,
    /// How far it trembles, in metres.
    pub flutter: f32,
    /// From 0 to 1, for neighbours to be out of step.
    pub phase: f32,
    /// How deep among its neighbours it is, from 0 to 1.
    pub inner: f32,
    /// Its layer's place in the file.
    pub layer: u16,
}
