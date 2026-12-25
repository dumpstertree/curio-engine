use crate::Selection;
use covers_core::ElementType;

/// Something done to a layer or a field in the lists, applied after they are drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum CoverAction {
    Select(Selection),
    Toggle(usize),
    StartRename(Selection),
    /// As it is being typed.
    Typing(Selection, String),
    Rename(Selection, String),
    Delete(Selection),
    Duplicate(Selection),
    Copy(Selection),
    /// After the chosen one of its kind.
    Paste,
    AddLayer(ElementType),
    AddField,
    /// To the place the other has.
    Move(Selection, Selection),
    Up(Selection),
    Down(Selection),
    /// Shows one layer without the others, or all again.
    Alone(usize),
    /// Shows a single element of a layer, large; none goes back to the ground.
    CloseUp(Option<usize>),
}
