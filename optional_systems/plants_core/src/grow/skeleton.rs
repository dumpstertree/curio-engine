use crate::{MarkedPoint, ModelPlacement, Ribbon, Sprite, Stem};

/// A plant as it grew, before it is made into meshes. Every detail level is made from the same one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skeleton {
    pub stems: Vec<Stem>,
    pub sprites: Vec<Sprite>,
    pub ribbons: Vec<Ribbon>,
    pub models: Vec<ModelPlacement>,
    pub points: Vec<MarkedPoint>,
}
