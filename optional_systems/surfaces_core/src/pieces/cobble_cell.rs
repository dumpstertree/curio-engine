/// The points of the cobbles that can be nearest, or next to it, somewhere in a cell.
#[derive(Debug, Clone, Default)]
pub struct CobbleCell {
    pub cell: Option<[i64; 2]>,
    /// Each one's column and row, and where it is.
    pub points: Vec<([i64; 2], [f32; 2])>,
}
