use curio_core::Project;
use serde::Deserialize;
use std::path::{Component, Path};

/// The part of a project's `.proj` file that names its editor plugins. The engine knows nothing of it.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
pub struct PluginList {
    /// Folders of plugin packages, from the project's folder.
    #[serde(default)]
    pub editor_plugins: Vec<String>,
}

impl PluginList {
    pub fn read(project: &Path) -> Result<PluginList, String> {
        let Some(file) = Project::find_file(project) else { return Ok(PluginList::default()) };
        let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let list: PluginList = serde_yaml::from_str(&text).map_err(|e| e.to_string())?;
        for folder in &list.editor_plugins {
            let inside = Path::new(folder)
                .components()
                .all(|x| matches!(x, Component::Normal(_) | Component::CurDir));
            if folder.trim().is_empty() || !inside {
                return Err(format!("editor_plugins: '{folder}' is not a folder in the project"));
            }
        }
        Ok(list)
    }
}
