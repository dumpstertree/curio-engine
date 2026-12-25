use crate::{Colour, ModelMesh, Picture};

/// Which cover to grow, and how it will be looked at.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverOptions {
    pub seed: u64,
    /// How many lines high the game draws, so that nothing is made thinner than the file's `min_pixels`.
    pub lines: u32,
    /// The camera's field of view from top to bottom, in degrees.
    pub view: f32,
    /// A colour everything leans to, and how far.
    pub tint: Option<(Colour, f32)>,
    /// The artist's own pictures that cards name.
    pub pictures: Vec<(String, Picture)>,
    /// The artist's own models that `model` layers name.
    pub models: Vec<(String, ModelMesh)>,
}

impl Default for CoverOptions {
    fn default() -> CoverOptions {
        CoverOptions {
            seed: 1,
            lines: 1080,
            view: 60.0,
            tint: None,
            pictures: vec![],
            models: vec![],
        }
    }
}

impl CoverOptions {
    pub fn seed(seed: u64) -> CoverOptions {
        CoverOptions { seed, ..Default::default() }
    }
}
