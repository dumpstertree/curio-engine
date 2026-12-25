//! The Curio editor's pile designer, as an editor plugin: `.pile` files open beside a live 3D view, and `Pile` facets
//! are drawn in compositions.
mod bottom;
mod built_cache;
mod built_view;
mod centre;
mod colours;
mod curve_widget;
mod field_widgets;
mod handles;
mod inspector;
mod models;
mod piece_action;
mod pieces_panel;
mod pile_editor;
mod pile_renderer;
mod scenery;
mod selection;
mod shown;
mod stand_on;
mod toolbar;
mod view_mode;

pub use built_view::BuiltView;
use curio_core::{Services, engine_stamp};
use curio_editor_api::EditorPlugin;
pub use piece_action::PieceAction;
pub use pile_editor::PileEditor;
pub use pile_renderer::PileRenderer;
pub use selection::Selection;
pub use stand_on::StandOn;
pub use view_mode::ViewMode;

curio_editor_api::editor_plugin!(
    EditorPlugin::new("Piles")
        .engine(engine_stamp(), |services| Services::set(services.cast()))
        .asset_editor(PileEditor::default())
        .facet_renderer(PileRenderer::default())
);
