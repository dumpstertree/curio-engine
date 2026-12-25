use placement_core::ListKind;

/// What the inspector shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Selection {
    /// The file itself: its notes.
    #[default]
    File,
    /// A rule, map, area, gathered piece or thing, by its id.
    Piece(ListKind, String),
}
