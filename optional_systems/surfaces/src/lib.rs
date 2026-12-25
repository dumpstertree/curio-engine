//! Draws surfaces made by `surfaces_core` in a game: the `.surface` asset, the `Surface` facet, and the meshes and materials
//! of a made surface. A game that wants the plain data instead calls `SurfaceAsset::lay`.
pub use crate::asset::surface_asset::SurfaceAsset;
pub use crate::data::surface_model::SurfaceModel;
pub use crate::facet::surface::Surface;
pub use surfaces_core;

pub mod asset {
    pub(crate) mod surface_asset;
}
pub mod data {
    pub(crate) mod surface_model;
}
pub mod facet {
    pub(crate) mod surface;
}
pub mod habit {
    pub(crate) mod draw_surfaces;
}
