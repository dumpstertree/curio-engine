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

#[path = "../../curio_editor/src/git/mod.rs"]
pub mod git;

#[path = "../../curio_editor/src/input_schemes/mod.rs"]
pub mod input_schemes;

#[path = "../../curio_editor/src/field_value.rs"]
pub mod field_value;

#[path = "../../curio_editor/src/yaml/mod.rs"]
pub mod yaml;

mod build_tests;
mod field_value_tests;
mod git_repo_tests;
mod input_schemes_tests;
mod new_project_tests;
mod yaml_tests;
