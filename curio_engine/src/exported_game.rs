use curio_core::File;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A game exported by the editor. Everything it needs is in the folder of the executable, which may be read-only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportedGame {
    pub title: String,
    /// Names the folder its saves go in, so it stays the same from version to version.
    pub id: String,
    pub width: i32,
    pub height: i32,
    #[serde(skip)]
    pub folder: PathBuf,
}

impl ExportedGame {
    pub const FILE: &'static str = "game.yaml";

    /// The game in `folder`; None when there is none and this is the plain player.
    pub fn read(folder: &Path) -> Option<Result<ExportedGame, String>> {
        let text = std::fs::read_to_string(folder.join(Self::FILE)).ok()?;
        let game = serde_yaml::from_str::<ExportedGame>(&text).map_err(|e| format!("{}: {e}", Self::FILE));
        Some(game.map(|game| ExportedGame { folder: folder.to_path_buf(), ..game }))
    }

    pub fn library_name() -> String {
        format!("game{}", std::env::consts::DLL_SUFFIX)
    }

    pub fn library(&self) -> PathBuf {
        self.folder.join(Self::library_name())
    }

    /// Where the game runs, and so where it leaves what it writes.
    pub fn user_folder(&self) -> PathBuf {
        PathBuf::from(File::get_save_path()).join(&self.id)
    }

    /// Makes the user's folder the working directory, with the game's `assets` in it: games read and write relative to it.
    pub fn enter(&self) -> Result<(), String> {
        let folder = self.user_folder();
        let failed = |e: std::io::Error| format!("{}: {e}", folder.display());
        std::fs::create_dir_all(&folder).map_err(failed)?;
        #[cfg(target_os = "linux")]
        link_assets(&self.folder.join("assets"), &folder.join("assets")).map_err(failed)?;
        // a game without its assets may start anyway and be subtly wrong
        #[cfg(not(target_os = "linux"))]
        return Err("exported games cannot find their assets on this system yet".to_string());
        #[cfg(target_os = "linux")]
        std::env::set_current_dir(&folder).map_err(failed)
    }
}

/// An AppImage is mounted somewhere else on every start, and two may run at once. So the link goes through an open
/// folder of the process that follows it, and is the same for all of them.
#[cfg(target_os = "linux")]
fn link_assets(assets: &Path, link: &Path) -> std::io::Result<()> {
    use std::os::fd::IntoRawFd;
    const ASSETS_FD: i32 = 200;
    extern "C" {
        fn dup2(from: i32, to: i32) -> i32;
    }

    if !assets.is_dir() {
        return Err(std::io::Error::other(format!("{} is missing", assets.display())));
    }
    let fd = std::fs::File::open(assets)?.into_raw_fd();
    if unsafe { dup2(fd, ASSETS_FD) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    let target = PathBuf::from(format!("/proc/self/fd/{ASSETS_FD}"));
    if std::fs::read_link(link).is_ok_and(|x| x == target) {
        return Ok(());
    }
    if link.is_symlink() {
        std::fs::remove_file(link)?;
    }
    match std::os::unix::fs::symlink(&target, link) {
        // another copy of the game was quicker
        Err(_) if std::fs::read_link(link).is_ok_and(|x| x == target) => Ok(()),
        result => result,
    }
}
