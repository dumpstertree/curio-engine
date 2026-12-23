use curio_core::File;
use serde::{Deserialize, Serialize};
use std::path::Path;

const LIMIT: usize = 12;

/// The projects opened on this machine, newest first, as (name, folder). Kept beside the other Curio data of the user.
#[derive(Default, Serialize, Deserialize)]
pub struct RecentProjects {
    #[serde(default)]
    pub projects: Vec<(String, String)>,
}

impl RecentProjects {
    fn path() -> String {
        File::join_path(&File::get_editor_path(), "recent_projects.yaml")
    }

    pub fn load() -> RecentProjects {
        serde_yaml::from_slice(&File::read(&RecentProjects::path())).unwrap_or_default()
    }

    pub fn add(&mut self, name: &str, folder: &str) {
        self.projects.retain(|(_, x)| x != folder);
        self.projects
            .insert(0, (name.to_string(), folder.to_string()));
        self.projects.truncate(LIMIT);
        self.save();
    }

    pub fn remove(&mut self, folder: &str) {
        self.projects.retain(|(_, x)| x != folder);
        self.save();
    }

    pub fn exists(folder: &str) -> bool {
        Path::new(folder).join("Cargo.toml").is_file()
    }

    fn save(&self) {
        if let Ok(text) = serde_yaml::to_string(self) {
            File::write(&RecentProjects::path(), text.as_bytes());
        }
    }
}
