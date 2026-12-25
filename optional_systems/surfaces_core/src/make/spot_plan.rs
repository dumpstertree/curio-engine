use design_core::maths::V3;

/// A named place something is painted at or starts from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpotPlan {
    pub place: V3,
    /// To its right and down it, seen from its front, each one long.
    pub right: V3,
    pub down: V3,
    /// The column it is on, whose side is not flat, and where round it and up it.
    pub column: Option<(usize, [f32; 2])>,
}
