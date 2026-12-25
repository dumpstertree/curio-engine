/// What the pointer does to a space being drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Tool {
    /// Chooses a shape and moves its points and corners.
    Move,
    Point,
    Line,
    Area,
    Open,
    Close,
    Tag(String),
    Untag(String),
    Raise,
    Lower,
}

impl Tool {
    pub fn paints(&self) -> bool {
        !matches!(self, Tool::Move | Tool::Point | Tool::Line | Tool::Area)
    }
}
