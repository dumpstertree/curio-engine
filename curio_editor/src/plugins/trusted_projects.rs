use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The projects whose editor plugins may run. Kept with the user's own data.
#[derive(Default, Serialize, Deserialize)]
pub struct TrustedProjects {
    #[serde(default)]
    projects: Vec<String>,
    #[serde(skip)]
    file: PathBuf,
}

impl TrustedProjects {
    pub fn load(file: &Path) -> TrustedProjects {
        let projects: TrustedProjects = std::fs::read(file)
            .ok()
            .and_then(|bytes| serde_yaml::from_slice(&bytes).ok())
            .unwrap_or_default();
        TrustedProjects { file: file.to_path_buf(), ..projects }
    }

    pub fn contains(&self, project: &Path) -> bool {
        self.projects.iter().any(|x| Path::new(x) == project)
    }

    pub fn add(&mut self, project: &Path) -> Result<(), String> {
        self.projects.push(project.to_string_lossy().to_string());
        let text = serde_yaml::to_string(self).map_err(|e| e.to_string())?;
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        std::fs::write(&self.file, text).map_err(|e| e.to_string())
    }
}
