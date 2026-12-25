//! Draws piles built by `piles_core` in a game: the `.pile` asset, the `Pile` facet, and the meshes and material of a
//! built pile. A game that wants the plain mesh data instead calls `PileAsset::build`, or `PileAsset::add_to` for many
//! piles in one mesh.
pub use crate::asset::piece_model_asset::PieceModelAsset;
pub use crate::asset::pile_asset::PileAsset;
pub use crate::data::pile_model::PileModel;
pub use crate::data::pile_model_level::PileModelLevel;
pub use crate::facet::pile::Pile;
pub use piles_core;

pub mod asset {
    pub(crate) mod piece_model_asset;
    pub(crate) mod pile_asset;
}
pub mod data {
    pub(crate) mod pile_model;
    pub(crate) mod pile_model_level;
}
pub mod facet {
    pub(crate) mod pile;
}
pub mod habit {
    pub(crate) mod draw_piles;
}
