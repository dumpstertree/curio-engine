/// Where a piece touches what is under it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contact {
    pub cells: usize,
    /// What it touches, by the grid's numbers.
    pub by: Vec<u32>,
    /// The mean way from its middle to where it touches, in columns.
    pub toward: [f32; 2],
    /// It is touched on every side of its middle, so it does not tip.
    pub steady: bool,
}
