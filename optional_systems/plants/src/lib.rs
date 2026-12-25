//! Draws plants grown by `plants_core` in a game: the `.plant` asset, the `Plant` facet, and the meshes and materials
//! of a grown plant. A game that wants the plain mesh data instead calls `PlantAsset::grow`.
pub use crate::asset::plant_asset::PlantAsset;
pub use crate::data::plant_model::{PlantModel, flat_foliage, vegetation_vertex};
pub use crate::data::plant_model_level::PlantModelLevel;
pub use crate::facet::plant::Plant;
pub use design_assets::{PictureAsset, foliage_settings};
pub use plants_core;

pub mod asset {
    pub(crate) mod plant_asset;
}
pub mod data {
    pub(crate) mod plant_model;
    pub(crate) mod plant_model_level;
}
pub mod facet {
    pub(crate) mod plant;
}
pub mod habit {
    pub(crate) mod draw_plants;
}
