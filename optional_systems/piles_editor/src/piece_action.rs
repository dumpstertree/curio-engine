use crate::Selection;
use piles_core::ShapeType;

/// Something done to a piece or a part in the lists, applied after they are drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum PieceAction {
    Select(Selection),
    Toggle(Selection),
    StartRename(Selection),
    /// As it is being typed.
    Typing(Selection, String),
    Rename(Selection, String),
    Delete(Selection),
    Duplicate(Selection),
    Copy(Selection),
    /// After the chosen one, or in the opened piece.
    Paste,
    AddPiece(ShapeType),
    AddPart(usize, ShapeType),
    /// To the place the other has.
    Move(Selection, Selection),
    Up(Selection),
    Down(Selection),
    Alone(usize),
    /// Shows a `parts` piece on its own, to work on its parts; none goes back to the pile.
    Open(Option<usize>),
}
