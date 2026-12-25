use crate::make::stand::Stand;

/// What a layer finds at a place.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Here {
    pub stand: Stand,
    /// By `OwnMap`.
    pub own: [f32; 6],
    pub age: f32,
    /// Metres to the nearest wall, on a floor.
    pub wall: f32,
}
