use curio_core::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path};

const KEY: &str = "export";

/// How a project is exported: the `export` part of its `.proj` file. The engine knows nothing of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportSettings {
    pub title: String,
    pub version: String,
    /// A png or jpeg in the project; empty for a plain one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    pub width: i32,
    pub height: i32,
    /// Files and folders in `assets` that do not go with the game.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub leave_out: Vec<String>,
    /// What another version of the editor keeps here, such as settings of one platform, so saving does not lose it.
    #[serde(flatten)]
    pub other: BTreeMap<String, serde_yaml::Value>,
}

impl Default for ExportSettings {
    fn default() -> ExportSettings {
        ExportSettings {
            title: String::new(),
            version: "0.1.0".to_string(),
            icon: String::new(),
            width: 1920,
            height: 1080,
            leave_out: vec![],
            other: BTreeMap::new(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Section {
    #[serde(default)]
    export: ExportSettings,
}

impl ExportSettings {
    pub fn read(project: &Project) -> Result<ExportSettings, String> {
        let mut settings = match Project::find_file(Path::new(&project.project_path)) {
            Some(file) => {
                let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
                let section: Section = serde_yaml::from_str(&text).map_err(|e| e.to_string())?;
                section.export
            }
            None => ExportSettings::default(),
        };
        if settings.title.trim().is_empty() {
            settings.title = project.name.clone();
        }
        Ok(settings)
    }

    /// Puts the settings in the `.proj` file and leaves the rest of it as it is.
    pub fn save(&self, project: &Project) -> Result<(), String> {
        let folder = Path::new(&project.project_path);
        let section = serde_yaml::to_string(&Section { export: self.clone() }).map_err(|e| e.to_string())?;
        let (file, text) = match Project::find_file(folder) {
            Some(file) => {
                let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
                (file, text)
            }
            None => {
                let new = Project { project_path: String::new(), ..project.clone() };
                (folder.join(format!("game.{}", Project::EXTENSION)), serde_yaml::to_string(&new).map_err(|e| e.to_string())?)
            }
        };
        let new = with_section(&text, &section);
        if new == text {
            return Ok(());
        }
        std::fs::write(&file, new).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Why it cannot be exported like this; None when it can.
    pub fn problem(&self, project: &Path) -> Option<String> {
        if !self.title.chars().any(|c| c.is_alphanumeric()) {
            return Some("Give it a title".to_string());
        }
        if self.title.contains(['/', '\\']) || self.title.contains(char::is_control) || self.title.starts_with('.') {
            return Some("The title names the file, so it cannot start with a dot or have slashes".to_string());
        }
        if self.version.is_empty()
            || !self
                .version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-+_".contains(c))
        {
            return Some("The version can have letters, digits and dots, such as 1.0.2".to_string());
        }
        if self.width < 64 || self.height < 64 {
            return Some("The window has to be at least 64 by 64".to_string());
        }
        if !self.icon.is_empty() && !project.join(&self.icon).is_file() {
            return Some(format!("The icon {} does not exist", self.icon));
        }
        self.leave_out.iter().find_map(|path| {
            let inside = !path.is_empty()
                && Path::new(path)
                    .components()
                    .all(|x| matches!(x, Component::Normal(_)));
            (!inside || !project.join("assets").join(path).exists()).then(|| format!("There is no assets/{path} to leave out"))
        })
    }
}

/// `text` with its top level `export` replaced by `section`, or `section` at its end.
fn with_section(text: &str, section: &str) -> String {
    let mut before = String::new();
    let mut after = String::new();
    let mut inside = false;
    let mut found = false;
    for line in text.lines() {
        let top_level = line.starts_with(|c: char| !c.is_whitespace() && c != '#' && c != '-');
        if top_level {
            inside = line
                .split_once(':')
                .is_some_and(|(key, _)| key.trim() == KEY);
            found |= inside;
        }
        // comments on what follows stand at the start of a line too
        if inside && line.starts_with('#') {
            inside = false;
        }
        if !inside {
            let part = if found { &mut after } else { &mut before };
            part.push_str(line);
            part.push('\n');
        }
    }
    format!("{before}{section}{after}")
}
