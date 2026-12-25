use crate::MAX_PATTERNS;
use crate::grow::followed::Followed;

/// What a layer finds at one place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// Those the layer reads; the rest are left at 0.
    pub patterns: [Followed; MAX_PATTERNS],
    /// Share of the layer's full density that grows here.
    pub share: f32,
    /// Share of its usual size: it grows shorter at an edge before it grows thinner.
    pub tall: f32,
}
