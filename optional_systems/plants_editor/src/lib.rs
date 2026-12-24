//! The Curio editor's plant designer, as an editor plugin: `.plant` files open beside a live 3D view, and `Plant`
//! facets are drawn in compositions.
mod curve_widget;
mod field_widgets;
mod grown_cache;
mod grown_view;
mod layer_action;
mod layers_panel;
mod plant_editor;
mod plant_renderer;
mod scenery;
mod selection;
mod view_mode;

use curio_core::{Services, engine_stamp};
use curio_editor_api::EditorPlugin;
pub use grown_view::GrownView;
pub use layer_action::LayerAction;
pub use plant_editor::PlantEditor;
pub use plant_renderer::PlantRenderer;
pub use selection::Selection;
pub use view_mode::ViewMode;

curio_editor_api::editor_plugin!(
    EditorPlugin::new("Plants")
        .engine(engine_stamp(), |services| Services::set(services.cast()))
        .asset_editor(PlantEditor::default())
        .facet_renderer(PlantRenderer::default())
);
