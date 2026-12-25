//! What a plugin of the Curio editor is made of. A plugin is a package with `crate-type = ["cdylib", "lib"]` that depends on
//! this one and names what it adds:
//!
//! ```ignore
//! curio_editor_api::editor_plugin!(EditorPlugin::new("Cards").asset_editor(CardEditor::default()));
//! ```
//!
//! A `FacetRenderer` draws facets in the composition editor the same way, and shows files in 3D.
//!
//! A project lists its plugins' folders in its `.proj` file, and the editor builds and loads them:
//!
//! ```yaml
//! editor_plugins:
//!     - "hall-card-editor"
//! ```
mod asset;
mod asset_editor;
mod asset_preview;
mod asset_view;
mod build_check;
mod description;
mod drawing;
mod drawn_mesh;
mod drawn_vegetation;
mod editor_plugin;
mod engine_link;
mod facet_renderer;
mod gpu_texture;
mod guarded;
mod guarded_renderer;
mod mesh_data;
mod scene_object;
mod vertex;
mod view_options;
mod view_response;

pub use asset::Asset;
pub use asset_editor::AssetEditor;
pub use asset_preview::AssetPreview;
pub use asset_view::AssetView;
pub use build_check::{stamp, EGUI_BUILD};
pub use description::Description;
pub use drawing::Drawing;
pub use drawn_mesh::DrawnMesh;
pub use drawn_vegetation::DrawnVegetation;
pub use editor_plugin::{start, EditorPlugin};
/// Draw with this one, never with an egui of the plugin's own.
pub use egui;
pub use engine_link::EngineLink;
pub use facet_renderer::FacetRenderer;
pub use gpu_texture::GpuTexture;
pub use guarded::Guarded;
pub use guarded_renderer::GuardedRenderer;
pub use mesh_data::MeshData;
pub use scene_object::SceneObject;
pub use vertex::Vertex;
pub use view_options::ViewOptions;
pub use view_response::ViewResponse;

/// Names what the editor finds in this library. Once per plugin.
#[macro_export]
macro_rules! editor_plugin {
    ($plugin:expr) => {
        /// Asked before anything else.
        #[unsafe(no_mangle)]
        pub extern "C" fn curio_editor_stamp() -> u64 {
            $crate::stamp()
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn curio_editor_plugin() -> *mut $crate::EditorPlugin {
            $crate::start(|| $plugin)
        }
    };
}
