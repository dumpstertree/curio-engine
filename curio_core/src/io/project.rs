use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A game the editor, the cabinet or the headless runner can load: a crate folder, described by a `.proj` file in it.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    /// The crate's folder. A file may leave it out, or name one this machine does not have: then it is the file's own folder.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project_path: String,
    #[serde(default)]
    pub build_args: Vec<String>,
}

impl Project {
    pub const EXTENSION: &'static str = "proj";

    /// Open a `.proj` file, or a folder: one without such a file still opens when it holds a game's `Cargo.toml`.
    /// That `Cargo.toml` itself stands for its folder.
    pub fn open(path: &Path) -> Result<Project, String> {
        let mut path = path
            .canonicalize()
            .map_err(|e| format!("{}: {}", path.display(), e))?;
        if path.is_file() && path.ends_with("Cargo.toml") {
            path.pop();
        }
        if path.is_file() {
            return Project::read(&path);
        }
        if let Some(file) = Project::find_file(&path) {
            return Project::read(&file);
        }
        let Ok(manifest) = std::fs::read_to_string(path.join("Cargo.toml")) else {
            return Err(format!("{} is not a project: it has no .proj file and no Cargo.toml", path.display()));
        };
        if !manifest.contains("[package]") || !manifest.contains("curio_core") {
            return Err(format!("{} is a Rust crate, but not a Curio game: it does not use curio_core", path.display()));
        }
        Ok(Project {
            name: folder_name(&path),
            project_path: path.to_string_lossy().to_string(),
            build_args: vec!["--release".to_string()],
        })
    }

    /// The `.proj` file in `folder`, the first by name if there are several.
    pub fn find_file(folder: &Path) -> Option<PathBuf> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
            .ok()?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|x| x == Project::EXTENSION))
            .collect();
        files.sort();
        files.into_iter().next()
    }

    /// Open the project in the working directory. Panics without one: the hosts that call this have nothing else to show.
    pub fn load_local() -> Project {
        let file = Project::find_file(Path::new(".")).unwrap_or_else(|| panic!("No project found in local directory: there is no .proj file"));
        match Project::open(&file) {
            Ok(project) => {
                println!("PROJECT LOADED: {}, {}", project.name, project.project_path);
                project
            }
            Err(e) => panic!("No project found in local directory: {}", e),
        }
    }

    fn read(file: &Path) -> Result<Project, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file.display(), e))?;
        let mut project: Project = serde_yaml::from_str(&text).map_err(|e| format!("{} is not a project file: {}", file.display(), e))?;
        let folder = file.parent().unwrap_or(Path::new("."));
        let is_crate = |path: &Path| path.join("Cargo.toml").is_file();
        // joining an absolute path replaces the folder, so this covers both kinds
        let named = folder.join(&project.project_path);
        let path = if is_crate(&named) { named } else { folder.to_path_buf() };
        if !is_crate(&path) {
            return Err(format!("{} has no Cargo.toml beside it", file.display()));
        }
        project.project_path = path
            .canonicalize()
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();
        if project.name.trim().is_empty() {
            project.name = folder_name(Path::new(&project.project_path));
        }
        Ok(project)
    }

    /// The library `cargo build` with `build_args` leaves for a host to load. Asks cargo, which knows about shared target folders
    /// and renamed libraries.
    pub fn library(&self) -> Result<PathBuf, String> {
        let output = Command::new("cargo")
            .args(["metadata", "--format-version", "1", "--no-deps"])
            .current_dir(&self.project_path)
            .output()
            .map_err(|e| format!("could not run cargo: {}", e))?;
        if !output.status.success() {
            return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {}", e))?;
        let target = metadata["target_directory"].as_str().unwrap_or("target");
        let manifest = Path::new(&self.project_path).join("Cargo.toml");
        let library = metadata["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|package| {
                package["manifest_path"]
                    .as_str()
                    .is_some_and(|x| Path::new(x) == manifest)
            })
            .flat_map(|package| package["targets"].as_array().into_iter().flatten())
            .find(|target| {
                target["crate_types"]
                    .as_array()
                    .is_some_and(|types| types.iter().any(|x| x == "cdylib"))
            })
            .and_then(|target| target["name"].as_str());
        let Some(library) = library else {
            return Err(format!("{} does not build a loadable library: its [lib] section needs crate-type = [\"cdylib\", \"lib\"]", manifest.display()));
        };
        let file = format!("{}{}{}", std::env::consts::DLL_PREFIX, library.replace('-', "_"), std::env::consts::DLL_SUFFIX);
        let path = Path::new(target).join(self.profile_folder()).join(file);
        if !path.is_file() {
            return Err(format!("the build did not leave {}", path.display()));
        }
        Ok(path)
    }

    /// The folder `library` is in, or cargo's usual one while that cannot be told.
    pub fn library_folder(&self) -> PathBuf {
        self.library()
            .ok()
            .and_then(|library| library.parent().map(|x| x.to_path_buf()))
            .unwrap_or_else(|| Path::new(&self.project_path).join("target/release"))
    }

    fn profile_folder(&self) -> &str {
        let mut args = self.build_args.iter().map(|x| x.as_str());
        while let Some(arg) = args.next() {
            let profile = match arg {
                "--release" | "-r" => Some("release"),
                "--profile" => args.next(),
                _ => arg.strip_prefix("--profile="),
            };
            match profile {
                Some("dev") => return "debug",
                Some(profile) => return profile,
                None => {}
            }
        }
        "debug"
    }
}

fn folder_name(path: &Path) -> String {
    path.file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default()
}
