use crate::{Colour, Picture, Surroundings};

/// Which plant to grow from a design, and where.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GrowOptions {
    pub seed: u64,
    /// One of the plant's named states.
    pub state: Option<String>,
    /// In place of the plant's own.
    pub scale: Option<f32>,
    pub age: Option<f32>,
    pub leafiness: Option<f32>,
    pub season: Option<f32>,
    /// A colour leaves lean to, and how far; in place of the plant's own.
    pub tint: Option<(Colour, f32)>,
    pub surroundings: Surroundings,
    /// Pictures of the artist's that fields name, by the name the file gives them.
    pub pictures: Vec<(String, Picture)>,
    /// Grows only the full detail level, as while a slider is dragged.
    pub quick: bool,
}

impl GrowOptions {
    pub fn seed(seed: u64) -> GrowOptions {
        GrowOptions { seed, ..Default::default() }
    }
}
