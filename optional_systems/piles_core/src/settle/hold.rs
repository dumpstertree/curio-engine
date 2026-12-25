/// Something that holds a piece up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hold {
    Ground,
    /// The mound inside the pile.
    Core,
    Wall,
    /// Another piece, by its place in `Built::placed`.
    Piece(usize),
}
