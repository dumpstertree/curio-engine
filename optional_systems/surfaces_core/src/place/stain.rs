use crate::Colour;

/// Something that stands on a surface and colours it round its foot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stain {
    pub at: [f32; 3],
    pub colour: Colour,
    /// Metres it fades to nothing over.
    pub reach: f32,
    /// How far it hides what is under it at its middle, from 0 to 1.
    pub strength: f32,
}
