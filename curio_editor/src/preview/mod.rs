//! Asset previews drawn by a real Curio: the same plugins and habits a game links, built into the editor,
//! so a `.glb`, `.anim` or `.comp` shows as the game would draw it without building the game.
//! The UI thread writes a `PreviewRequest`; `PreviewStage` (a habit) spawns it; frames come back as RGBA.

pub mod orbit_camera;
pub mod plugin_views;
pub mod preview_bounds;
pub mod preview_impulse;
pub mod preview_report;
pub mod preview_request;
pub mod preview_runner;
pub mod preview_scene;
pub mod preview_stage;
pub mod preview_ui_box;
pub mod preview_ui_event;
pub mod preview_view;

// these systems are only reached through the habits and facets they register with ctor, so link them by name
extern crate animators;
extern crate camera;
extern crate lighting;
extern crate rendering_dynamic;
extern crate rendering_image;
extern crate rendering_static;
extern crate rendering_text;
extern crate tween;
extern crate ui_overlay;

pub use orbit_camera::OrbitCamera;
pub use plugin_views::PluginViews;
pub use preview_bounds::PreviewBounds;
pub use preview_report::{PreviewReport, PREVIEW_LOG, PREVIEW_REPORT};
pub use preview_request::{PreviewRequest, PREVIEW_REQUEST};
pub use preview_runner::PreviewRunner;
pub use preview_scene::PreviewScene;
pub use preview_ui_box::PreviewUiBox;
pub use preview_view::PreviewView;
