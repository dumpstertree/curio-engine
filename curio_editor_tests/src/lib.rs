//! The editor is a binary, so what it can share is compiled in here by path: the starter game a new project gets
//! (an engine change that breaks it fails this build) and the code that writes it.

#[path = "../../curio_editor/template/src/lib.rs"]
pub mod starter_game;

#[path = "../../curio_editor/src/new_project.rs"]
pub mod new_project;

#[path = "../../curio_editor/src/git/mod.rs"]
pub mod git;

mod git_repo_tests;
mod new_project_tests;
