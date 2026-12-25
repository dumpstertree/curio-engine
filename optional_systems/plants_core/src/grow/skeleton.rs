use crate::{MarkedPoint, ModelPlacement, Ribbon, Sprite, Stem};

/// A plant as it grew, before it is made into meshes. Every detail level is made from the same one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skeleton {
    pub stems: Vec<Stem>,
    pub sprites: Vec<Sprite>,
    pub ribbons: Vec<Ribbon>,
    pub models: Vec<ModelPlacement>,
    pub points: Vec<MarkedPoint>,
    /// The middle of its crown and how far it reaches each way; none for what has no inside, as a climber on its wall.
    pub crown: Option<([f32; 3], [f32; 3])>,
}
