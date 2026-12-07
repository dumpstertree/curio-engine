//! Spine animations, baked on the CPU into per-frame triangles any renderer can draw
//! (`rendering_dynamic` in 3D, `ui_overlay` in the ui).
pub use asset::spine_asset::SpineAsset;
pub use data::spine_animation::SpineAnimation;
pub use data::spine_frame::SpineFrame;
pub use data::spine_mesh::SpineMesh;

pub mod asset {
    pub mod spine_asset;
}
pub mod data {
    pub mod spine_animation;
    pub mod spine_frame;
    pub mod spine_mesh;
}
// Spine runtime, adopted from rusty_spine (see runtime/README.md). It owns the spine-c host
// callbacks (`_spUtil_readFile`, `_spAtlasPage_createTexture`, ...); override them through
// `runtime::extension`, not by defining the symbols again.
pub mod runtime;
