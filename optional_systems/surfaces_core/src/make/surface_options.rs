use crate::{Colour, Picture};

/// Which surface to make, and how.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceOptions {
    pub seed: u64,
    /// Texels to a metre.
    pub texels: f32,
    /// In place of the file's own; none keeps it.
    pub age: Option<f32>,
    /// Layers only, see-through where there are none, to lie over a mesh or a wall the game already has.
    pub over: bool,
    /// The colour of what it lies over, in place of the file's `base`.
    pub own: Option<Colour>,
    /// Metres it stands off what it lies on.
    pub lift: f32,
    /// A colour everything leans to, and how far.
    pub tint: Option<(Colour, f32)>,
    /// The most texels to a side of a picture.
    pub largest: u32,
    /// The artist's own pictures that marks name.
    pub pictures: Vec<(String, Picture)>,
    /// The map `Look::Map` shows: one of the ground's, of `OWN_MAPS`, or one the surface leaves.
    pub shown_map: String,
}

impl Default for SurfaceOptions {
    fn default() -> SurfaceOptions {
        SurfaceOptions {
            seed: 1,
            texels: 16.0,
            age: None,
            over: false,
            own: None,
            lift: 0.0,
            tint: None,
            largest: 2048,
            pictures: vec![],
            shown_map: String::new(),
        }
    }
}

impl SurfaceOptions {
    pub fn seed(seed: u64) -> SurfaceOptions {
        SurfaceOptions { seed, ..Default::default() }
    }
}
