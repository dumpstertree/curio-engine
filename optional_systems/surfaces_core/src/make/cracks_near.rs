use crate::make::crack_line::CrackLine;
use std::collections::HashMap;
use std::rc::Rc;

type Found = HashMap<(usize, [i32; 2]), Rc<Vec<CrackLine>>>;

/// The cracks of a layer that keep to no piece, by the sheet and the squares of it they were looked for in.
#[derive(Debug, Clone, Default)]
pub struct CracksNear {
    /// All that can reach a square as large as a crack is long. Only what has grown so far.
    pub cells: Found,
    /// Those that pass close to a small square.
    pub spots: Found,
    /// The small square last looked in, and what was there.
    pub at: Option<(usize, [i32; 2])>,
    pub lines: Rc<Vec<CrackLine>>,
}
