use crate::export::{icon, ExportSettings, SharedLibraries};
use curio_engine::exported_game::ExportedGame;
use std::path::{Path, PathBuf};

/// The folder an AppImage is made of: the player beside the game, and what both need.
pub struct AppDir {
    pub folder: PathBuf,
    pub needed: SharedLibraries,
    id: String,
}

impl AppDir {
    /// `id` names the program, its icon and the folder its saves go in.
    pub fn create(folder: &Path, id: &str, settings: &ExportSettings, project: &Path, player: &Path, library: &Path) -> Result<AppDir, String> {
        let bin = folder.join("usr/bin");
        let lib = folder.join("usr/lib");
        make(&bin)?;
        make(&lib)?;
        copy(player, &bin.join(id))?;
        copy(library, &bin.join(ExportedGame::library_name()))?;
        let game = ExportedGame {
            title: settings.title.trim().to_string(),
            id: id.to_string(),
            width: settings.width,
            height: settings.height,
            folder: PathBuf::new(),
        };
        write(&bin.join(ExportedGame::FILE), serde_yaml::to_string(&game).map_err(|e| e.to_string())?)?;

        make(&bin.join("assets"))?;
        let left_out: Vec<PathBuf> = settings.leave_out.iter().map(PathBuf::from).collect();
        copy_assets(&project.join("assets"), Path::new(""), &bin.join("assets"), &left_out)?;

        let needed = SharedLibraries::of(&[player, library])?;
        for file in &needed.files {
            copy(file, &lib.join(file.file_name().unwrap_or_default()))?;
        }

        let picture = (!settings.icon.is_empty()).then(|| project.join(&settings.icon));
        let png = icon(picture.as_deref())?;
        write(&folder.join(format!("{id}.png")), &png)?;
        write(&folder.join(".DirIcon"), &png)?;
        write(&folder.join(format!("{id}.desktop")), desktop_entry(id, settings))?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(format!("usr/bin/{id}"), folder.join("AppRun")).map_err(|e| format!("AppRun: {e}"))?;
        Ok(AppDir {
            folder: folder.to_path_buf(),
            needed,
            id: id.to_string(),
        })
    }

    /// Starts the player just far enough to know that it can load the game.
    pub fn check(&self, home: &Path) -> Result<(), String> {
        let output = std::process::Command::new(self.folder.join("usr/bin").join(&self.id))
            .arg("--curio-check")
            // it makes the folder for its saves, which is of no use here
            .env("HOME", home)
            .current_dir(home)
            .output()
            .map_err(|e| format!("the exported game could not be started: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!("the exported game does not start: {}", String::from_utf8_lossy(&output.stderr).trim()))
    }
}

fn desktop_entry(id: &str, settings: &ExportSettings) -> String {
    let title = settings.title.trim();
    let version = &settings.version;
    format!("[Desktop Entry]\nType=Application\nName={title}\nExec={id}\nIcon={id}\nStartupWMClass={id}\nCategories=Game;\nTerminal=false\nX-AppImage-Version={version}\n")
}

/// Copies what is in `from`, except the editor's `.meta` files, hidden files and what is left out.
fn copy_assets(from: &Path, inside: &Path, to: &Path, left_out: &[PathBuf]) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(from) else { return Ok(()) };
    for entry in entries.flatten() {
        let inside = inside.join(entry.file_name());
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if hidden || left_out.contains(&inside) || inside.extension().is_some_and(|x| x == "meta") {
            continue;
        }
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            make(&to)?;
            copy_assets(&path, &inside, &to, left_out)?;
        } else {
            copy(&path, &to)?;
        }
    }
    Ok(())
}

fn make(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", from.display()))
}

fn write(file: &Path, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    std::fs::write(file, bytes).map_err(|e| format!("{}: {e}", file.display()))
}
