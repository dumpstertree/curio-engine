use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Which plugins the user switched off in which project. Kept with the user's own data, so it does not change the project.
#[derive(Default, Serialize, Deserialize)]
pub struct PluginSettings {
    #[serde(default)]
    off: BTreeMap<String, BTreeSet<String>>,
    #[serde(skip)]
    file: PathBuf,
}

impl PluginSettings {
    pub fn load(file: &Path) -> PluginSettings {
        let settings: PluginSettings = std::fs::read(file)
            .ok()
            .and_then(|bytes| serde_yaml::from_slice(&bytes).ok())
            .unwrap_or_default();
        PluginSettings { file: file.to_path_buf(), ..settings }
    }

    pub fn is_on(&self, project: &Path, plugin: &str) -> bool {
        !self
            .off
            .get(project.to_string_lossy().as_ref())
            .is_some_and(|x| x.contains(plugin))
    }

    pub fn set(&mut self, project: &Path, plugin: &str, on: bool) -> Result<(), String> {
        let off = self
            .off
            .entry(project.to_string_lossy().to_string())
            .or_default();
        if on {
            off.remove(plugin);
        } else {
            off.insert(plugin.to_string());
        }
        self.off.retain(|_, off| !off.is_empty());
        let text = serde_yaml::to_string(self).map_err(|e| e.to_string())?;
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        std::fs::write(&self.file, text).map_err(|e| e.to_string())
    }
}
