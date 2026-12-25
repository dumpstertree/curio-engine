use crate::pieces::cobble_cell::CobbleCell;

/// What a pattern last worked out, so the next point beside it need not again.
#[derive(Debug, Clone, Default)]
pub struct Nearby {
    /// A piece's column and row and its sides, in the pattern's own directions.
    pub square: Option<([i64; 2], [f32; 2], [f32; 2])>,
    /// The points of the cobbles that matter to a cell, each with its column and row, for the last few cells.
    pub cobbles: Vec<CobbleCell>,
    /// How far round it is, which changes how wide the pieces are.
    pub girth: Option<f32>,
}
