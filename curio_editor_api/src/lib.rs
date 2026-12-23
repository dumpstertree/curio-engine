//! What a plugin of the Curio editor is made of. A plugin is a package with `crate-type = ["cdylib", "lib"]` that depends on
//! this one and names what it adds:
//!
//! ```ignore
//! curio_editor_api::editor_plugin!(EditorPlugin::new("Cards").asset_editor(CardEditor::default()));
//! ```
//!
//! A project lists its plugins' folders in its `.proj` file, and the editor builds and loads them:
//!
//! ```yaml
//! editor_plugins:
//!     - "hall-card-editor"
//! ```
mod asset;
mod asset_editor;
mod build_check;
mod editor_plugin;
mod guarded;

pub use asset::Asset;
pub use asset_editor::AssetEditor;
pub use build_check::{stamp, EGUI_BUILD};
pub use editor_plugin::{start, EditorPlugin};
/// Draw with this one, never with an egui of the plugin's own.
pub use egui;
pub use guarded::Guarded;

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
