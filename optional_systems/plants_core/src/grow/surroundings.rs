use crate::grow::lamp::Lamp;
use crate::grow::maths::V3;
use crate::{Obstacle, Surface};

/// What the game says about where a plant grows, in the plant's own space with its root at the origin.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Surroundings {
    /// The smallest and largest corner of the room it must stay inside.
    pub bounds: Option<(V3, V3)>,
    /// Pieces of wall, floor and ceiling for climbers. Those that share an edge are joined.
    pub surfaces: Vec<Surface>,
    pub obstacles: Vec<Obstacle>,
    /// Height under which nothing but the trunk may reach out, as over a walkway.
    pub clear_below: Option<f32>,
    pub lamps: Vec<Lamp>,
    /// In place of the plant's own.
    pub sun: Option<V3>,
    /// Height of the ground at the root, and its rise per metre along x and z.
    pub ground_height: f32,
    pub ground_slope: [f32; 2],
}

impl Surroundings {
    pub fn ground_at(&self, x: f32, z: f32) -> f32 {
        self.ground_height + self.ground_slope[0] * x + self.ground_slope[1] * z
    }
}
