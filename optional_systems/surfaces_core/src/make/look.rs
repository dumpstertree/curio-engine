use crate::Follows;

/// What a surface is painted as: itself, or something about it for the editor to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Look {
    #[default]
    Real,
    /// Every piece in a grey of its own.
    Pieces,
    /// How broken it is, from black to white.
    Broken,
    /// How high it is, from black to white.
    Height,
    /// How much of one layer there is, by its place in the file.
    Layer(usize),
    /// Itself, dark but for what a layer that follows this can take.
    Follows(Follows),
    /// Itself, with a line round the piece with this number.
    Piece(u64),
    /// The map `SurfaceOptions::shown_map` names, from black to white.
    Map,
}
