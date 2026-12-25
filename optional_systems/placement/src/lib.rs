//! Fills a game's spaces by rules: the `.placement` and `.space` assets. `PlacementAsset::place` gives a list of what
//! goes where, and the game does what it likes with it.
pub use crate::asset::placement_asset::PlacementAsset;
pub use crate::asset::space_asset::SpaceAsset;
pub use placement_core;
pub use placement_core::{Filler, Item, PlaceOptions, Placed, Shape, Space};

pub mod asset {
    pub(crate) mod placement_asset;
    pub(crate) mod space_asset;
}
