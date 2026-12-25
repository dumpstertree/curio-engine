use crate::Like;

/// What one of a rule's likes made of a spot.
#[derive(Debug, Clone, PartialEq)]
pub struct LikeScore {
    pub map: String,
    /// The map's value there.
    pub value: f32,
    pub like: Like,
    /// What the score was multiplied by: 1 costs nothing.
    pub factor: f32,
}
