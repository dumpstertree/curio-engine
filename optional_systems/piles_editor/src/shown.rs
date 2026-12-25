/// Which pieces the view draws, and which it lights up.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    /// The chosen design, by its place in the file.
    pub piece: Option<usize>,
    /// The one placed piece that was clicked.
    pub picked: Option<usize>,
    /// Only this design.
    pub alone: Option<usize>,
    /// Only this many pieces, in the order they were put down.
    pub steps: Option<usize>,
    /// One `parts` piece is shown on its own, its parts picked apart.
    pub opened: bool,
    pub part: Option<usize>,
}
