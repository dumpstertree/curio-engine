use crate::{BuiltLevel, Fix, LeftOut, Picture, PlacedPiece};
use design_core::maths::V3;

/// What building a pile gives a game: a mesh for each detail level, the picture they are coloured from, where each piece
/// lies, and what did not fit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Built {
    pub levels: Vec<BuiltLevel>,
    /// Empty for one built with a palette of the game's own, whose picture it is coloured from.
    pub picture: Picture,
    /// The smallest and largest corner of the full pile, for spacing and collision.
    pub low: V3,
    pub high: V3,
    /// How much larger or smaller than designed it came out.
    pub scale: f32,
    pub placed: Vec<PlacedPiece>,
    pub left_out: Vec<LeftOut>,
    /// Everything that was put right as it was built.
    pub fixes: Vec<Fix>,
    /// Seconds it took to build.
    pub seconds: f32,
}

impl Built {
    /// How wide it is, the larger of both ways across the ground.
    pub fn width(&self) -> f32 {
        (self.high[0] - self.low[0]).max(self.high[2] - self.low[2])
    }

    pub fn height(&self) -> f32 {
        self.high[1] - self.low[1]
    }
}
