//! The artist's own files that designs name, read once as plain data: pictures, and `.glb` models. Shared by the plant, pile
//! and cover systems, so none of them links another.
mod model_mesh_asset;
mod picture_asset;

pub use model_mesh_asset::ModelMeshAsset;
pub use picture_asset::PictureAsset;
