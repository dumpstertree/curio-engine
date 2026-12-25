use crate::Picture;

/// A picture laid over the floor from corner to corner, whose alpha is how far it hides it: a cover's own stain.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StainSheet {
    pub picture: Picture,
    /// Where its left top corner is, as x and z.
    pub min: [f32; 2],
    pub max: [f32; 2],
}
