use crate::{Obstacle, Surface};
use design_core::maths::V3;

/// What the game says about where a pile lies, in the pile's own space with its middle at the origin.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Surroundings {
    /// The smallest and largest corner of the room it must stay inside.
    pub bounds: Option<(V3, V3)>,
    /// Pieces of wall and ceiling, their fronts toward the pile. Pieces keep in front of them and may lean on them.
    pub walls: Vec<Surface>,
    /// Things pieces keep clear of.
    pub avoid: Vec<Obstacle>,
    /// Height of the ground at the middle, and its rise per metre along x and z.
    pub ground_height: f32,
    pub ground_slope: [f32; 2],
}

impl Surroundings {
    pub fn ground_at(&self, x: f32, z: f32) -> f32 {
        self.ground_height + self.ground_slope[0] * x + self.ground_slope[1] * z
    }
}
