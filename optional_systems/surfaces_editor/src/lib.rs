//! The Curio editor's surface designer, as an editor plugin: `.surface` files open beside a live 3D view of a corner of a
//! room, and `Surface` facets are drawn in compositions.
mod bottom;
mod centre;
mod colours;
mod curve_widget;
mod field_widgets;
mod inspector;
mod known;
mod laid_cache;
mod laid_sheet;
mod laid_view;
mod lists_panel;
mod mark_handles;
mod pick;
mod project_files;
mod scenery;
mod selection;
mod stand_on;
mod surface_action;
mod surface_editor;
mod surface_renderer;
mod toolbar;
mod try_places;
mod view_mode;

use curio_core::{Services, engine_stamp};
use curio_editor_api::EditorPlugin;
pub use selection::Selection;
pub use stand_on::StandOn;
pub use surface_action::SurfaceAction;
pub use surface_editor::SurfaceEditor;
pub use surface_renderer::SurfaceRenderer;
pub use try_places::TRY_PLACES;
pub use view_mode::ViewMode;

curio_editor_api::editor_plugin!(
    EditorPlugin::new("Surfaces")
        .engine(engine_stamp(), |services| Services::set(services.cast()))
        .asset_editor(SurfaceEditor::default())
        .facet_renderer(SurfaceRenderer::default())
);
