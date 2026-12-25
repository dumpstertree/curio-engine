use crate::PileMesh;

/// One detail level of a built pile.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BuiltLevel {
    /// Metres from the camera it takes over at.
    pub from: f32,
    pub casts_shadows: bool,
    pub mesh: PileMesh,
    /// How many pieces it keeps.
    pub pieces: usize,
    /// Triangles by the design's place in the file.
    pub piece_triangles: Vec<usize>,
}
