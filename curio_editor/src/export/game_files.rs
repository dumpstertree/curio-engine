use crate::export::{icon, ExportSettings};
use curio_engine::exported_game::ExportedGame;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A built game, ready for a platform to pack.
pub struct GameFiles<'a> {
    /// Names the program, its icon and the folder its saves go in.
    pub id: String,
    pub settings: &'a ExportSettings,
    pub project: &'a Path,
    pub player: PathBuf,
    pub library: PathBuf,
}

impl GameFiles<'_> {
    pub fn program(&self) -> String {
        format!("{}{}", self.id, std::env::consts::EXE_SUFFIX)
    }

    /// Lays the game out in `folder` as its player looks for it.
    pub fn put(&self, folder: &Path) -> Result<(), String> {
        let assets = folder.join("assets");
        make(&assets)?;
        copy(&self.player, &folder.join(self.program()))?;
        copy(&self.library, &folder.join(ExportedGame::library_name()))?;
        let game = ExportedGame {
            title: self.settings.title.clone(),
            id: self.id.clone(),
            width: self.settings.width,
            height: self.settings.height,
            folder: PathBuf::new(),
        };
        write(&folder.join(ExportedGame::FILE), serde_yaml::to_string(&game).map_err(|e| e.to_string())?)?;
        let left_out: Vec<PathBuf> = self.settings.leave_out.iter().map(PathBuf::from).collect();
        copy_assets(&self.project.join("assets"), Path::new(""), &assets, &left_out)
    }

    /// Starts the player in `folder` just far enough to know that it can load the game.
    pub fn check(&self, folder: &Path, work: &Path) -> Result<(), String> {
        let home = work.join("home");
        make(&home)?;
        let output = Command::new(folder.join(self.program()))
            .arg("--curio-check")
            // it makes the folder for its saves, which is of no use here
            .env("HOME", &home)
            .env("LOCALAPPDATA", &home)
            .current_dir(&home)
            .output()
            .map_err(|e| format!("the exported game could not be started: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!("the exported game does not start: {}", String::from_utf8_lossy(&output.stderr).trim()))
    }

    /// The game's icon as a square png.
    pub fn icon(&self) -> Result<Vec<u8>, String> {
        let file = &self.settings.icon;
        icon(
            (!file.is_empty())
                .then(|| self.project.join(file))
                .as_deref(),
        )
    }

    /// The name of the file players get, without its extension.
    pub fn file_name(&self) -> String {
        format!("{}-{}-{}", self.settings.title, self.settings.version, std::env::consts::ARCH)
    }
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

pub fn make(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))
}

pub fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", from.display()))
}

pub fn write(file: &Path, bytes: impl AsRef<[u8]>) -> Result<(), String> {
    std::fs::write(file, bytes).map_err(|e| format!("{}: {e}", file.display()))
}
