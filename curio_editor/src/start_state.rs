use crate::fs_ops;
use crate::new_project::NewProject;
use crate::recent_projects::RecentProjects;
use std::sync::mpsc::{Receiver, TryRecvError};

/// The start screen: recent projects, and the forms for opening one and making a new one.
pub struct StartState {
    /// Covers the editor. Always true while no project is open.
    pub shown: bool,
    pub recent: RecentProjects,
    /// Some while the new-project form is up.
    pub new_project: Option<NewProject>,
    /// The typed path of a project to open.
    pub path: String,
    pub error: Option<String>,
    /// The first text field takes the keyboard on the next frame.
    pub focus: bool,
    // the file dialog blocks, so it runs on its own thread (see AssetState::pending_import)
    dialog: Option<Receiver<Option<String>>>,
}

impl StartState {
    pub fn new() -> StartState {
        StartState {
            shown: true,
            recent: RecentProjects::load(),
            new_project: None,
            path: String::new(),
            error: None,
            focus: true,
            dialog: None,
        }
    }

    pub fn show_open(&mut self) {
        self.shown = true;
        self.new_project = None;
        self.error = None;
        self.focus = true;
    }

    /// Suggests the folder the last project is in, since games tend to sit side by side.
    pub fn show_new(&mut self) {
        let beside_last = self
            .recent
            .projects
            .iter()
            .map(|(_, folder)| std::path::Path::new(folder))
            .find_map(|folder| folder.parent().filter(|parent| parent.is_dir()));
        let location = beside_last
            .map(|x| x.to_path_buf())
            .or_else(std::env::home_dir)
            .unwrap_or_default();
        self.shown = true;
        self.new_project = Some(NewProject {
            name: String::new(),
            location: location.to_string_lossy().to_string(),
        });
        self.error = None;
        self.focus = true;
    }

    pub fn is_browsing(&self) -> bool {
        self.dialog.is_some()
    }

    /// Asks for a project file to open, or for the folder a new project goes in while that form is up.
    pub fn browse(&mut self) {
        let pick = if self.new_project.is_some() { fs_ops::pick_folder } else { fs_ops::pick_project };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(pick()).ok());
        self.dialog = Some(rx);
    }

    /// The path picked in the dialog, once it closes with one.
    pub fn poll_dialog(&mut self) -> Option<String> {
        match self.dialog.as_ref()?.try_recv() {
            Err(TryRecvError::Empty) => None,
            picked => {
                self.dialog = None;
                picked.ok().flatten()
            }
        }
    }
}
