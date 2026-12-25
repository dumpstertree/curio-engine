use crate::Piece;

/// Smaller things gathered round each one a rule places: a piece the file names and shares, or the rule's own.
#[derive(Debug, Clone, PartialEq)]
pub enum Around {
    Named(String),
    Own(Piece),
}
