use crate::{Colour, ModelMesh, Surroundings};

/// Which pile to build from a design, and where.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PileOptions {
    pub seed: u64,
    /// In place of the pile's own.
    pub scale: Option<f32>,
    /// A colour it leans to, and how far; in place of the pile's own.
    pub tint: Option<(Colour, f32)>,
    pub surroundings: Surroundings,
    /// The artist's models, by the names the file gives them.
    pub models: Vec<(String, ModelMesh)>,
    /// Builds only the full detail level, as while a slider is dragged.
    pub quick: bool,
}

impl PileOptions {
    pub fn seed(seed: u64) -> PileOptions {
        PileOptions { seed, ..Default::default() }
    }
}
