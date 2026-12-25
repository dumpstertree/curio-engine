use crate::Hold;
use design_core::maths::V3;

/// One piece as it lies in a pile.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPiece {
    /// Its design's id, and that design's place in the file.
    pub id: String,
    pub piece: usize,
    /// Where its own origin is: the middle of a made shape, the origin of a `parts` piece or of a `.glb`.
    pub position: V3,
    /// Its own x, y and z axes, scaled: a point p of its own is at `position + x * p.x + y * p.y + z * p.z`.
    pub axes: [V3; 3],
    /// Metres, its longest side as the design gives it.
    pub size: f32,
    /// Its smallest and largest corner.
    pub low: V3,
    pub high: V3,
    /// The `.glb` it is, for a `model` piece.
    pub model: Option<String>,
    pub holds: Vec<Hold>,
    /// Share of its underside that touches what holds it.
    pub touching: f32,
}

impl PlacedPiece {
    /// It rests on so little that it may look as if it floats.
    pub fn is_shaky(&self) -> bool {
        self.touching < 0.04
    }
}
