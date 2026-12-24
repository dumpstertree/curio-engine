use crate::grow::maths::V3;

/// A `.glb` of a `mesh` layer, hung on the plant.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelPlacement {
    pub layer: String,
    pub model: String,
    pub position: V3,
    /// Its own x, y and z axes, scaled.
    pub axes: [V3; 3],
}
