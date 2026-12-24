use crate::grow::maths::V3;

/// A lamp that leaves within `reach` turn to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    pub position: V3,
    pub reach: f32,
}
