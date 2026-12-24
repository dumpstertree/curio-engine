use crate::export::game_files::{copy, make, write};
use crate::export::linux::SharedLibraries;
use crate::export::GameFiles;
use std::path::{Path, PathBuf};

/// The folder an AppImage is made of: the game, and the libraries it needs.
pub struct AppDir {
    pub folder: PathBuf,
    /// Where the game is in there.
    pub game: PathBuf,
    pub needed: SharedLibraries,
}

impl AppDir {
    pub fn create(folder: &Path, game: &GameFiles) -> Result<AppDir, String> {
        let bin = folder.join("usr/bin");
        // the player looks for them here (see curio_engine/build.rs)
        let lib = folder.join("usr/lib");
        make(&lib)?;
        game.put(&bin)?;
        let needed = SharedLibraries::of(&[&game.player, &game.library])?;
        for file in &needed.files {
            copy(file, &lib.join(file.file_name().unwrap_or_default()))?;
        }

        let id = &game.id;
        let png = game.icon()?;
        write(&folder.join(format!("{id}.png")), &png)?;
        write(&folder.join(".DirIcon"), &png)?;
        write(&folder.join(format!("{id}.desktop")), desktop_entry(game))?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(format!("usr/bin/{}", game.program()), folder.join("AppRun")).map_err(|e| format!("AppRun: {e}"))?;
        Ok(AppDir { folder: folder.to_path_buf(), game: bin, needed })
    }
}

fn desktop_entry(game: &GameFiles) -> String {
    let (id, title, version) = (&game.id, &game.settings.title, &game.settings.version);
    format!("[Desktop Entry]\nType=Application\nName={title}\nExec={id}\nIcon={id}\nStartupWMClass={id}\nCategories=Game;\nTerminal=false\nX-AppImage-Version={version}\n")
}
