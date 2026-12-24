use crate::Colour;
use crate::grow::maths::V3;

/// A long blade along a stem, as a banana leaf: its middle line and half width at each point.
#[derive(Debug, Clone, PartialEq)]
pub struct Ribbon {
    pub layer: usize,
    /// Where, which way across, half its width, and how far along it is.
    pub points: Vec<(V3, V3, f32, f32)>,
    /// Gaps torn into it, as shares along it.
    pub tears: Vec<f32>,
    pub colours: [Colour; 2],
    pub two_sided: bool,
    pub key: u64,
}
