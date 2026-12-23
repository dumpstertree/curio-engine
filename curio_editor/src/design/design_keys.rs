use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

/// The user's access keys by server. Kept with the user's own data, never in a project.
#[derive(Default, Serialize, Deserialize)]
pub struct DesignKeys {
    #[serde(default)]
    keys: BTreeMap<String, String>,
    #[serde(skip)]
    path: PathBuf,
}

impl DesignKeys {
    pub fn load(path: &Path) -> DesignKeys {
        let keys: DesignKeys = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_yaml::from_slice(&bytes).ok())
            .unwrap_or_default();
        DesignKeys { path: path.to_path_buf(), ..keys }
    }

    pub fn get(&self, host: &str) -> Option<&str> {
        self.keys.get(host).map(|x| x.as_str())
    }

    pub fn hosts(&self) -> impl Iterator<Item = &String> {
        self.keys.keys()
    }

    /// None forgets the key.
    pub fn set(&mut self, host: &str, key: Option<&str>) -> Result<(), String> {
        match key {
            // a line break would let a pasted key add headers of its own
            Some(key) => self.keys.insert(
                host.to_string(),
                key.chars()
                    .filter(|c| !c.is_control())
                    .collect::<String>()
                    .trim()
                    .to_string(),
            ),
            None => self.keys.remove(host),
        };
        self.save()
            .map_err(|e| format!("The key could not be saved: {e}"))
    }

    fn save(&self) -> Result<(), String> {
        let text = serde_yaml::to_string(self).map_err(|e| e.to_string())?;
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&self.path).map_err(|e| e.to_string())?;
        // the mode above is only for a new file
        #[cfg(unix)]
        file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))
            .map_err(|e| e.to_string())?;
        file.write_all(text.as_bytes()).map_err(|e| e.to_string())
    }
}
