use crate::{Fix, Foliage, GrownLevel, MarkedPoint, ModelPlacement, Picture};

/// What growing a plant gives a game: meshes at each level, the picture they are drawn with, and its measurements.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Grown {
    pub levels: Vec<GrownLevel>,
    pub picture: Picture,
    /// Metres, for placing it and for collision.
    pub trunk_radius: f32,
    pub crown_radius: f32,
    pub height: f32,
    pub crown_base: f32,
    pub points: Vec<MarkedPoint>,
    pub models: Vec<ModelPlacement>,
    /// Everything out of range that was put right.
    pub fixes: Vec<Fix>,
    /// The layers' ids, parents first, as `PlantVertex::layer` counts them.
    pub layers: Vec<String>,
    /// How each of those layers' leaves take light and wind, and how all the bark does.
    pub foliage: Vec<Foliage>,
    pub bark: Foliage,
    /// Metres over which one level fades into the next.
    pub level_fade: f32,
    /// Seconds it took to grow.
    pub seconds: f32,
}
