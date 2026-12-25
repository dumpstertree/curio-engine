/// What the ground is painted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GroundLook {
    /// Its own colour, stained by the cover.
    Stained,
    /// A heat map of a field.
    Field(usize),
    /// A heat map of how much of the ground is hidden.
    Thickness,
}
