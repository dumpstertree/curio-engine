//! The artist's own files that designs name, read once as plain data: pictures, and `.glb` models; and how designed
//! layers are lit and moved, as the engine takes it. Shared by the plant, pile
//! and cover systems, so none of them links another.
mod foliage_settings;
mod model_mesh_asset;
mod picture_asset;

pub use foliage_settings::foliage_settings;
pub use model_mesh_asset::ModelMeshAsset;
pub use picture_asset::PictureAsset;
