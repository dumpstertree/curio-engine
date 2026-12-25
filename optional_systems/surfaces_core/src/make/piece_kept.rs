use crate::Colour;
use crate::make::crack_line::CrackLine;
use design_core::maths::V3;

/// What a piece is like, worked out once from its middle and its number.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PieceKept {
    /// Its own number.
    pub key: u64,
    /// The layers that took it away, by bit.
    pub gone: u32,
    pub colour: Colour,
    /// Moves the patterns on it, so none runs on from the next.
    pub offset: V3,
    /// By layer, with how far along it they have come.
    pub cracks: Vec<(usize, f32, Vec<CrackLine>)>,
}
