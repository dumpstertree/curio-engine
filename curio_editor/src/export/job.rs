use crate::export::cargo::cargo_build;
use crate::export::{write_app_image, AppDir, ExportEvent, ExportSettings, Exported};
use crate::new_project::engine_root;
use curio_core::{File, Project};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

/// The program at the start of every AppImage (github.com/AppImage/type2-runtime, MIT), and its checksum.
const RUNTIME: &str = "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-";
#[cfg(target_arch = "aarch64")]
const RUNTIME_SHA256: &str = "00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444";
#[cfg(not(target_arch = "aarch64"))]
const RUNTIME_SHA256: &str = "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d";

/// One export, run on a thread of its own.
pub struct Job {
    pub project: Project,
    pub settings: ExportSettings,
    pub events: Sender<ExportEvent>,
    pub cancelled: Arc<AtomicBool>,
}

impl Job {
    /// The folder in the project that exports go in.
    pub const FOLDER: &'static str = "export";

    pub fn run(self) {
        let work = Path::new(&self.project.project_path)
            .join(Self::FOLDER)
            .join(".work");
        let result = self.export(&work);
        std::fs::remove_dir_all(&work).ok();
        self.events.send(ExportEvent::Done(result)).ok();
    }

    fn export(&self, work: &Path) -> Result<Exported, String> {
        let project = Path::new(&self.project.project_path);
        let out = project.join(Self::FOLDER);
        // left by an export that was cut short
        std::fs::remove_dir_all(work).ok();
        std::fs::create_dir_all(work).map_err(|e| format!("{}: {e}", work.display()))?;
        // keeps the folder out of git without a change to the project's own files
        let ignore = out.join(".gitignore");
        if !ignore.exists() {
            std::fs::write(&ignore, "*\n").map_err(|e| format!("{}: {e}", ignore.display()))?;
        }

        self.step("Building the game")?;
        let game = release(&self.project);
        cargo_build(project, &game.build_args, &self.events, &self.cancelled).map_err(|e| self.explain("The game", e))?;
        let library = game.library()?;

        self.step("Building the player")?;
        let args = ["--release", "-p", "curio_engine", "--bin", "curio_engine"].map(str::to_string);
        let programs = cargo_build(&engine_root()?, &args, &self.events, &self.cancelled).map_err(|e| self.explain("The player", e))?;
        let player = programs
            .last()
            .ok_or("cargo did not say where the player is")?;

        self.step("Collecting files")?;
        let id = id(&library);
        let app = AppDir::create(&work.join("AppDir"), &id, &self.settings, project, player, &library)?;
        self.step("Checking that it starts")?;
        let home = work.join("home");
        std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
        app.check(&home)?;

        let runtime = self.runtime(work)?;
        self.step("Packing")?;
        // written beside the last export and then moved over it, which may be running
        let packed = work.join("packed");
        write_app_image(&app.folder, &runtime, &packed)?;
        self.go_on()?;
        let name = format!("{}-{}-{}.AppImage", self.settings.title.trim(), self.settings.version, std::env::consts::ARCH);
        let file = out.join(name);
        std::fs::rename(&packed, &file).map_err(|e| format!("{}: {e}", file.display()))?;
        let bytes = std::fs::metadata(&file).map_or(0, |x| x.len());
        Ok(Exported {
            file,
            bytes,
            glibc: app.needed.glibc,
            keyboard: app.needed.keyboard,
        })
    }

    fn step(&self, text: &str) -> Result<(), String> {
        self.go_on()?;
        self.events.send(ExportEvent::Step(text.to_string())).ok();
        Ok(())
    }

    fn go_on(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::SeqCst) {
            return Err("Cancelled".to_string());
        }
        Ok(())
    }

    fn explain(&self, what: &str, error: String) -> String {
        if self.cancelled.load(Ordering::SeqCst) {
            return error;
        }
        format!("{what}: {error}")
    }

    /// The AppImage runtime, downloaded the first time and kept with the editor's settings.
    fn runtime(&self, work: &Path) -> Result<Vec<u8>, String> {
        let kept = PathBuf::from(File::get_editor_path()).join(format!("appimage-runtime-{}", &RUNTIME_SHA256[..12]));
        if !kept.is_file() || checksum(&kept)? != RUNTIME_SHA256 {
            self.step("Downloading the AppImage runtime")?;
            let new = work.join("runtime");
            let output = Command::new("curl")
                .args(["-sSfL", "--max-time", "120", "-o"])
                .arg(&new)
                .arg(format!("{RUNTIME}{}", std::env::consts::ARCH))
                .output()
                .map_err(|e| format!("could not run curl: {e}"))?;
            if !output.status.success() {
                return Err(format!("the AppImage runtime could not be downloaded: {}", String::from_utf8_lossy(&output.stderr).trim()));
            }
            if checksum(&new)? != RUNTIME_SHA256 {
                return Err("the downloaded AppImage runtime is not the expected file".to_string());
            }
            std::fs::create_dir_all(File::get_editor_path()).map_err(|e| e.to_string())?;
            std::fs::copy(&new, &kept).map_err(|e| format!("{}: {e}", kept.display()))?;
        }
        std::fs::read(&kept).map_err(|e| format!("{}: {e}", kept.display()))
    }
}

fn checksum(file: &Path) -> Result<String, String> {
    let output = Command::new("sha256sum")
        .arg(file)
        .output()
        .map_err(|e| format!("could not run sha256sum: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    // a name with a backslash in it puts one before the sum
    Ok(text
        .trim_start_matches('\\')
        .split(' ')
        .next()
        .unwrap_or_default()
        .to_string())
}

/// The project as it is exported: as it is played, but never a debug build.
fn release(project: &Project) -> Project {
    let mut project = project.clone();
    let has_profile = project
        .build_args
        .iter()
        .any(|x| x == "--release" || x == "-r" || x.starts_with("--profile"));
    if !has_profile {
        project.build_args.push("--release".to_string());
    }
    project
        .build_args
        .retain(|x| !x.starts_with("--message-format"));
    project
}

/// From the crate's name and not the title, which may change after people have saves.
fn id(library: &Path) -> String {
    let name = library.file_stem().unwrap_or_default().to_string_lossy();
    name.strip_prefix(std::env::consts::DLL_PREFIX)
        .unwrap_or(&name)
        .replace('_', "-")
}
