//! Draws covers grown by `covers_core` in a game: the `.cover` asset, the `Cover` facet, and the meshes and material of the
//! tiles near the camera. A game that wants the plain mesh data instead calls `CoverAsset::grow`.
pub use crate::asset::cover_asset::CoverAsset;
pub use crate::data::cover_model::{CoverModel, vegetation_vertex};
pub use crate::facet::cover::Cover;
pub use covers_core;

pub mod asset {
    pub(crate) mod cover_asset;
}
pub mod data {
    pub(crate) mod cover_model;
    pub(crate) mod kept_tile;
}
pub mod facet {
    pub(crate) mod cover;
}
pub mod habit {
    pub(crate) mod draw_covers;
}
