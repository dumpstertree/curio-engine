/// A corner of a pile's mesh, in the pile's own space.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PileVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// Into the pile's picture.
    pub uv: [f32; 2],
    /// Which of `Built::placed` it is of, or `NOT_A_PIECE` for the mound inside.
    pub piece: u32,
    /// Which part of a `parts` piece, or `u16::MAX`.
    pub part: u16,
}

pub const NOT_A_PIECE: u32 = u32::MAX;
