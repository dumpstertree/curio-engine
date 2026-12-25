use design_core::maths::V3;

/// Where an element stands and which way: enough to stand it on any surface, so nothing that builds one takes up for up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Root {
    pub place: V3,
    /// The way it grows.
    pub up: V3,
    /// The way the surface under it faces.
    pub normal: V3,
    /// The way it bends or points, at right angles to `up`.
    pub ahead: V3,
}
