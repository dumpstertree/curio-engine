use crate::Selection;
use placement_core::{ListKind, Piece};

/// What the panel keeps between frames.
pub struct ListState<'a> {
    pub selection: &'a mut Selection,
    pub alone: &'a mut Option<String>,
    pub renaming: &'a mut Option<(ListKind, String, String)>,
    /// What is about to be deleted though it is used, and what by.
    pub deleting: &'a mut Option<(ListKind, String, Vec<String>)>,
    pub clipboard: &'a mut Option<(ListKind, Piece)>,
    /// What the pointer is on, for highlighting the rules that use it.
    pub hovered: &'a mut Option<(ListKind, String)>,
}
