//! The 3D view of compositions and models: plugins turn facets into meshes, and this draws them.
mod composition_objects;
mod drawn_scene;
mod scene_renderer;

pub use composition_objects::{asset_object, composition_objects};
pub use drawn_scene::DrawnScene;
pub use scene_renderer::SceneRenderer;
