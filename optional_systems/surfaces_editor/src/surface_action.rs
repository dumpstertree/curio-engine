use crate::Selection;
use surfaces_core::LayerType;

/// Something done to a layer in the list, applied after it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceAction {
    Select(Selection),
    Toggle(usize),
    StartRename(usize),
    /// As it is being typed.
    Typing(usize, String),
    Rename(usize, String),
    Delete(usize),
    Duplicate(usize),
    Copy(usize),
    /// Over the chosen one.
    Paste,
    /// Over all the others.
    Add(LayerType),
    /// To the place the other has.
    Move(usize, usize),
    /// Over the one above it.
    Raise(usize),
    /// Under the one below it.
    Lower(usize),
    /// Shows one layer without the others, or all again.
    Alone(usize),
}
