//! Writes a new game: a small scene to walk around in, set up for the editor.

use curio_core::{InputSchemes, Project};
use std::path::{Path, PathBuf};

const CARGO_TOML: &str = include_str!("../template/Cargo.toml.template");
const FILES: &[(&str, &str)] = &[
    ("build.rs", include_str!("../template/build.rs")),
    ("src/lib.rs", include_str!("../template/src/lib.rs")),
    ("src/events.rs", include_str!("../template/src/events.rs")),
    ("src/scene.rs", include_str!("../template/src/scene.rs")),
    ("src/player.rs", include_str!("../template/src/player.rs")),
    (InputSchemes::FILE_NAME, include_str!("../template/input.manifest")),
    (".gitignore", include_str!("../template/gitignore.template")),
    ("asset.manifest", "manifest: []\n"),
];

/// What the new-project form asks for.
#[derive(Debug, Default, Clone)]
pub struct NewProject {
    pub name: String,
    /// The folder the project's own folder goes in.
    pub location: String,
}

impl NewProject {
    /// The name as cargo accepts it: "My Game!" becomes "my-game".
    pub fn crate_name(&self) -> String {
        let spaced: String = self
            .name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { ' ' })
            .collect();
        spaced.split_whitespace().collect::<Vec<_>>().join("-")
    }

    pub fn folder(&self) -> PathBuf {
        expand_home(self.location.trim()).join(self.crate_name())
    }

    /// Why it cannot be created as filled in; None when it can.
    pub fn problem(&self) -> Option<String> {
        let name = self.crate_name();
        if name.is_empty() {
            return Some("Give it a name with letters in it".to_string());
        }
        if name.starts_with(|c: char| c.is_ascii_digit()) {
            return Some("The name cannot start with a digit".to_string());
        }
        // cargo refuses a crate named like one it depends on, and rustc one named like a built-in or a keyword
        let taken = CARGO_TOML
            .lines()
            .filter_map(|line| line.split_once(" = ").map(|(key, _)| key))
            .chain(["core", "std", "alloc", "proc-macro", "test", "crate", "self", "super", "fn", "mod", "use", "type", "struct", "enum", "trait", "impl"])
            .any(|x| x.replace('_', "-") == name);
        if taken {
            return Some(format!("\"{name}\" is already the name of something the game uses"));
        }
        if self.location.trim().is_empty() {
            return Some("Choose where to put it".to_string());
        }
        if !expand_home(self.location.trim()).is_absolute() {
            return Some("The location has to be a full path".to_string());
        }
        let folder = self.folder();
        if folder.is_file() || std::fs::read_dir(&folder).is_ok_and(|mut entries| entries.next().is_some()) {
            return Some(format!("{} already exists", folder.display()));
        }
        None
    }

    /// Writes the project and returns its folder.
    pub fn create(&self) -> Result<PathBuf, String> {
        if let Some(problem) = self.problem() {
            return Err(problem);
        }
        let engine = engine_root()?;
        let folder = self.folder();
        let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
        std::fs::create_dir_all(folder.join("src")).map_err(failed)?;
        std::fs::create_dir_all(folder.join("assets")).map_err(failed)?;

        let folder = folder.canonicalize().map_err(failed)?;
        let engine = relative(&folder, &engine)
            .to_string_lossy()
            .replace('\\', "/");
        let fill = |text: &str| {
            text.replace("{{crate}}", &self.crate_name())
                .replace("{{engine}}", &engine)
        };
        let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).map_err(|e| format!("{}: {e}", folder.join(name).display()));
        write("Cargo.toml", &fill(CARGO_TOML))?;
        for (name, text) in FILES {
            write(name, &fill(text))?;
        }
        // no project_path: the folder can be moved or cloned anywhere
        let project = Project {
            name: self.name.trim().to_string(),
            project_path: String::new(),
            build_args: vec!["--release".to_string()],
        };
        let text = serde_yaml::to_string(&project).map_err(|e| e.to_string())?;
        write(&format!("{}.{}", self.crate_name(), Project::EXTENSION), &text)?;
        Ok(folder)
    }
}

/// The engine this editor was built from. A game has to use the same one, since the two share types across the library boundary.
fn engine_root() -> Result<PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or(Path::new("/"));
    if !root.join("curio_core/Cargo.toml").is_file() {
        return Err(format!("This editor was built from the engine at {}, which is no longer there. Build the editor again from where the engine is now.", root.display()));
    }
    root.canonicalize().map_err(|e| e.to_string())
}

/// The way from `from` to `to`, or `to` itself when they share nothing but the root.
fn relative(from: &Path, to: &Path) -> PathBuf {
    let shared = from
        .components()
        .zip(to.components())
        .take_while(|(a, b)| a == b)
        .count();
    if shared <= 1 {
        return to.to_path_buf();
    }
    let up = from.components().skip(shared).map(|_| "..");
    up.map(PathBuf::from)
        .chain(
            to.components()
                .skip(shared)
                .map(|x| PathBuf::from(x.as_os_str())),
        )
        .collect()
}

/// A typed path may start with `~`.
pub fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix('~'), std::env::home_dir()) {
        (Some(rest), Some(home)) if rest.is_empty() || rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(path),
    }
}
