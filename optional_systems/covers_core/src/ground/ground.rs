use crate::GroundColour;
use placement_core::{Placed, PlacementFile, Space};
use std::sync::Arc;

/// What a cover grows on, as a game or the editor describes it: the same `Space` placement fills.
#[derive(Debug, Clone, Default)]
pub struct Ground {
    /// None is flat, open ground without an end.
    pub space: Option<Arc<Space>>,
    /// What placement left behind, whose traces `trace` maps read.
    pub placed: Option<Arc<Placed>>,
    /// A placement whose maps the cover may use beside its own.
    pub placement: Option<Arc<PlacementFile>>,
    /// The seed those maps are worked out with, so they are the placement's own; none takes the cover's.
    pub map_seed: Option<u64>,
    /// What the ground looks like from place to place, for feet to blend into; none takes the file's `ground_colour`.
    pub colour: Option<GroundColour>,
}

impl Ground {
    /// Flat, open ground without an end.
    pub fn endless() -> Ground {
        Ground::default()
    }

    pub fn new(space: impl Into<Arc<Space>>) -> Ground {
        Ground { space: Some(space.into()), ..Ground::default() }
    }

    /// Flat, open ground `width` by `depth` metres, its middle at the origin.
    pub fn patch(width: f32, depth: f32) -> Ground {
        let squares = |x: f32| (x.clamp(1.0, 1000.0) / 0.5).ceil() as usize;
        let mut space = Space::new(squares(width), squares(depth), 0.5);
        space.origin = [space.size()[0] * -0.5, space.size()[1] * -0.5];
        Ground::new(space)
    }
}
