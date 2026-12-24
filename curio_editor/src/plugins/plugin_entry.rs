use crate::plugins::{LoadedPlugin, PluginState};
use std::path::PathBuf;

/// A plugin in the editor's list, whether it is loaded or not.
pub struct PluginEntry {
    /// The project's own, from its `.proj` file. Otherwise it comes with the engine.
    pub of_project: bool,
    /// As the project lists it, or its folder's name in the engine.
    pub name: String,
    /// `title` in its Cargo.toml under `[package.metadata.curio]`, or else its name. Known before it is built.
    pub title: String,
    /// What its Cargo.toml says it does.
    pub description: String,
    pub folder: PathBuf,
    pub state: PluginState,
    // while it is built again this is the last one that worked
    pub loaded: Option<LoadedPlugin>,
}

impl PluginEntry {
    pub fn new(of_project: bool, name: &str, folder: PathBuf) -> PluginEntry {
        let manifest = std::fs::read_to_string(folder.join("Cargo.toml")).unwrap_or_default();
        PluginEntry {
            of_project,
            name: name.to_string(),
            title: line(&manifest, "title").unwrap_or(name.to_string()),
            description: line(&manifest, "description").unwrap_or_default(),
            folder,
            state: PluginState::Waiting,
            loaded: None,
        }
    }

    pub fn is_on(&self) -> bool {
        self.state != PluginState::Off
    }

    /// What the user's settings know it by.
    pub fn key(&self) -> String {
        format!("{}:{}", if self.of_project { "project" } else { "engine" }, self.name)
    }
}

/// The text of a line `name = "text"` in a Cargo.toml.
fn line(manifest: &str, name: &str) -> Option<String> {
    let value = manifest
        .lines()
        .find_map(|line| line.strip_prefix(name)?.trim_start().strip_prefix('='))?;
    Some(value.trim().trim_matches('"').to_string())
}
