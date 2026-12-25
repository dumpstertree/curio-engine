use crate::Why;

/// Pieces that found no place in a pile.
#[derive(Debug, Clone, PartialEq)]
pub struct LeftOut {
    pub piece: String,
    pub count: usize,
    /// What stopped most of them.
    pub why: Why,
}
