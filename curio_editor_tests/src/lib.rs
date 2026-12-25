//! The editor is a binary, so what it can share is compiled in here by path: the starter game a new project gets
//! (an engine change that breaks it fails this build) and the code that writes it.

#[path = "../../curio_editor/template/src/lib.rs"]
pub mod starter_game;

#[path = "../../curio_editor/src/new_project.rs"]
pub mod new_project;

#[path = "../../curio_editor/src/build/mod.rs"]
pub mod build;
#[path = "../../curio_editor/src/log_level.rs"]
pub mod log_level;

#[path = "../../curio_editor/src/export/mod.rs"]
pub mod export;

#[path = "../../curio_editor/src/git/mod.rs"]
pub mod git;

#[path = "../../curio_editor/src/input_schemes/mod.rs"]
pub mod input_schemes;

#[path = "../../curio_editor/src/field_value.rs"]
pub mod field_value;

#[path = "../../curio_editor/src/text/mod.rs"]
pub mod text;
#[path = "../../curio_editor/src/yaml/mod.rs"]
pub mod yaml;

#[path = "../../curio_editor/src/design/mod.rs"]
pub mod design;
// what a design fetch is made of
#[path = "../../curio_editor/src/asset_files.rs"]
pub mod asset_files;
#[path = "../../curio_editor/src/entry_type.rs"]
pub mod entry_type;
#[path = "../../curio_editor/src/figma.rs"]
pub mod figma;
#[path = "../../curio_editor/src/meta_file.rs"]
pub mod meta_file;
#[path = "../../curio_editor/src/penpot/mod.rs"]
pub mod penpot;
#[path = "../../curio_editor/src/plugins/mod.rs"]
pub mod plugins;
#[path = "../../curio_editor/src/prefab_transforms.rs"]
pub mod prefab_transforms;
#[path = "../../curio_editor/src/prefab_types.rs"]
pub mod prefab_types;
#[path = "../../curio_editor/src/scene/mod.rs"]
pub mod scene;

// the composition editor
#[path = "../../curio_editor/src/asset_manifest.rs"]
pub mod asset_manifest;
#[path = "../../curio_editor/src/manifest_entry.rs"]
pub mod manifest_entry;
#[path = "../../curio_editor/src/prefab_history.rs"]
pub mod prefab_history;
#[path = "../../curio_editor/src/prefab_resolver.rs"]
pub mod prefab_resolver;
#[path = "../../curio_editor/src/prefab_state.rs"]
pub mod prefab_state;
#[path = "../../curio_editor/src/prefab_step.rs"]
pub mod prefab_step;

mod build_tests;
mod design_tests;
mod export_tests;
#[cfg(test)]
mod fake_server;
mod field_value_tests;
mod git_repo_tests;
mod input_schemes_tests;
mod new_project_tests;
mod plugin_tests;
mod prefab_undo_tests;
mod scene_tests;
mod vegetation_view_tests;
mod yaml_tests;
