use crate::design::DesignSource;
use serde::{Deserialize, Serialize};

/// The project's `design.links`. It holds no keys, so it can be shared like the rest of the project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DesignSources {
    #[serde(default)]
    pub designs: Vec<DesignSource>,
}

impl DesignSources {
    pub const FILE_NAME: &'static str = "design.links";

    /// A project without the file has no designs.
    pub fn load(project: &str) -> Result<DesignSources, String> {
        match std::fs::read_to_string(DesignSources::path(project)) {
            Ok(text) if text.trim().is_empty() => Ok(DesignSources::default()),
            Ok(text) => serde_yaml::from_str(&text).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(DesignSources::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn save(&self, project: &str) -> Result<(), String> {
        let text = serde_yaml::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(DesignSources::path(project), text).map_err(|e| e.to_string())
    }

    pub fn path(project: &str) -> String {
        format!("{}/{}", project.trim_end_matches('/'), DesignSources::FILE_NAME)
    }
}
