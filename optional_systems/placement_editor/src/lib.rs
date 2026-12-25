//! The Curio editor's placement designer, as an editor plugin: `.placement` files open beside a live view of a space
//! filled by them, and `.space` files open with drawing tools.
mod bottom;
mod centre;
mod colour_by;
mod colours;
mod curve_widget;
mod field_widgets;
mod graph_widget;
mod inspector;
mod job;
mod known;
mod list_action;
mod list_state;
mod lists_panel;
mod look;
mod models;
mod news;
mod outcome;
mod part;
mod placement_editor;
mod plan_view;
mod row_info;
mod selection;
mod space_editor;
mod space_meshes;
mod spaces;
mod tool;
mod view_settings;
mod worker;

pub use colour_by::ColourBy;
use curio_editor_api::EditorPlugin;
use job::Job;
use known::Known;
pub use list_action::ListAction;
use list_state::ListState;
use look::Look;
use models::Models;
use news::News;
pub use outcome::Outcome;
pub use part::Part;
pub use placement_editor::PlacementEditor;
use plan_view::PlanView;
use row_info::RowInfo;
pub use selection::Selection;
pub use space_editor::SpaceEditor;
use spaces::Spaces;
pub use tool::Tool;
pub use view_settings::ViewSettings;
use worker::Worker;

curio_editor_api::editor_plugin!(
    EditorPlugin::new("Placement")
        .asset_editor(PlacementEditor::default())
        .asset_editor(SpaceEditor::default())
);
