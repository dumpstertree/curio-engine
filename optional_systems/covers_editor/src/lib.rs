//! The Curio editor's cover designer, as an editor plugin: `.cover` files open beside a live 3D view of a wide piece of
//! ground, and `Cover` facets are drawn in compositions.
mod bottom;
mod centre;
mod close_up;
mod colours;
mod cover_action;
mod cover_editor;
mod cover_renderer;
mod curve_widget;
mod field_widgets;
mod ground_look;
mod grown_cache;
mod grown_view;
mod inspector;
mod known;
mod lists_panel;
mod project_files;
mod scenery;
mod selection;
mod spaces;
mod tile_view;
mod toolbar;
mod view_mode;

pub use cover_action::CoverAction;
pub use cover_editor::CoverEditor;
pub use cover_renderer::CoverRenderer;
use curio_core::{Services, engine_stamp};
use curio_editor_api::EditorPlugin;
pub use grown_view::GrownView;
pub use selection::Selection;
pub use view_mode::ViewMode;

curio_editor_api::editor_plugin!(
    EditorPlugin::new("Covers")
        .engine(engine_stamp(), |services| Services::set(services.cast()))
        .asset_editor(CoverEditor::default())
        .facet_renderer(CoverRenderer::default())
);
