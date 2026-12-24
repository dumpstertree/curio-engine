use crate::export::cargo::cargo_build;
use crate::export::game_files::{make, write};
use crate::export::{ExportEvent, ExportSettings, Exported, GameFiles, Platform};
use crate::new_project::engine_root;
use curio_core::Project;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;

/// One export, run on a thread of its own.
pub struct Job {
    pub project: Project,
    pub settings: ExportSettings,
    pub platform: &'static dyn Platform,
    pub events: Sender<ExportEvent>,
    pub cancelled: Arc<AtomicBool>,
}

impl Job {
    /// The folder in the project that exports go in, each platform's in one of its own.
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
        if let Some(blocker) = self.platform.blocker() {
            return Err(blocker);
        }
        let project = Path::new(&self.project.project_path);
        let exports = project.join(Self::FOLDER);
        // left by an export that was cut short
        std::fs::remove_dir_all(work).ok();
        make(work)?;
        // keeps the folder out of git without a change to the project's own files
        let ignore = exports.join(".gitignore");
        if !ignore.exists() {
            write(&ignore, "*\n")?;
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

        let files = GameFiles {
            id: id(&library),
            settings: &self.settings,
            project,
            player: player.clone(),
            library,
        };
        let out = exports.join(self.platform.id());
        make(&out)?;
        self.platform
            .pack(&files, work, &out, &|text| self.step(text))
    }

    fn step(&self, text: &str) -> Result<(), String> {
        if self.cancelled.load(Ordering::SeqCst) {
            return Err("Cancelled".to_string());
        }
        self.events.send(ExportEvent::Step(text.to_string())).ok();
        Ok(())
    }

    fn explain(&self, what: &str, error: String) -> String {
        if self.cancelled.load(Ordering::SeqCst) {
            return error;
        }
        format!("{what}: {error}")
    }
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
