use crate::plugins::{PluginEvent, PluginList, TrustedProjects, build, load};
use curio_editor_api::{EditorPlugin, Guarded};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

/// The open project's editor plugins.
pub struct PluginHost {
    /// Their folders, as the project lists them.
    pub folders: Vec<String>,
    /// The plugins that could not be loaded, and why.
    pub failed: Vec<(String, String)>,
    /// The user was asked and said not now.
    pub declined: bool,
    project: PathBuf,
    trusted: TrustedProjects,
    loaded: Vec<EditorPlugin>,
    // being loaded, to take the place of the ones above when all are done
    next: Vec<EditorPlugin>,
    started: bool,
    job: Option<Receiver<PluginEvent>>,
}

impl PluginHost {
    pub fn new(project: &str, trusted: &Path) -> PluginHost {
        let project = PathBuf::from(project);
        let mut host = PluginHost {
            folders: vec![],
            failed: vec![],
            declined: false,
            trusted: TrustedProjects::load(trusted),
            loaded: vec![],
            next: vec![],
            started: false,
            job: None,
            project,
        };
        host.read_list();
        host
    }

    fn read_list(&mut self) {
        self.failed.clear();
        self.folders.clear();
        if self.project.as_os_str().is_empty() {
            return;
        }
        match PluginList::read(&self.project) {
            Ok(list) => self.folders = list.editor_plugins,
            Err(e) => self.failed.push(("The project file".to_string(), e)),
        }
    }

    /// Whether the user still has to say that this project's plugins may run. Nothing of them is built or loaded before.
    pub fn needs_permission(&self) -> bool {
        !self.folders.is_empty() && !self.trusted.contains(&self.project)
    }

    pub fn allow(&mut self) {
        // when it cannot be saved the user is asked again the next time, which is no reason to stop now
        if let Err(e) = self.trusted.add(&self.project) {
            eprintln!("[plugins] trusted projects could not be saved: {e}");
        }
        self.declined = false;
    }

    pub fn is_building(&self) -> bool {
        self.job.is_some()
    }

    /// Builds all plugins again and loads what comes out. The ones in use stay until then.
    pub fn reload(&mut self) {
        if self.job.is_some() {
            return;
        }
        self.read_list();
        self.started = true;
        if self.needs_permission() {
            self.declined = false;
            self.started = false;
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.job = Some(rx);
        self.next.clear();
        let (project, folders) = (self.project.clone(), self.folders.clone());
        std::thread::spawn(move || {
            for folder in folders {
                let library = build(&project.join(&folder));
                if tx.send(PluginEvent::Built(folder, library)).is_err() {
                    return;
                }
            }
        });
    }

    /// Starts the first build once it may, and loads what was built. True when a build ended.
    pub fn tick(&mut self) -> bool {
        if !self.started && !self.folders.is_empty() && !self.needs_permission() {
            self.reload();
        }
        loop {
            let Some(job) = &self.job else { return false };
            match job.try_recv() {
                Ok(PluginEvent::Built(folder, library)) => match library.and_then(|library| load(&library)) {
                    Ok(plugin) => self.next.push(plugin),
                    Err(e) => self.failed.push((folder, e)),
                },
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    self.loaded = std::mem::take(&mut self.next);
                    return true;
                }
            }
        }
    }

    pub fn names(&self) -> Vec<&str> {
        self.loaded.iter().map(|x| x.name.as_str()).collect()
    }

    /// The editor for files that end in `extension`, which has its dot as in `fs_ops::file_ext`.
    pub fn asset_editor(&mut self, extension: &str) -> Option<&mut (dyn Guarded + 'static)> {
        let extension = extension.trim_start_matches('.').to_lowercase();
        if extension.is_empty() {
            return None;
        }
        self.loaded
            .iter_mut()
            .flat_map(|plugin| plugin.asset_editors.iter_mut())
            .find(|editor| {
                editor
                    .extensions()
                    .is_ok_and(|list| list.contains(&extension))
            })
            .map(|editor| editor.as_mut())
    }

    /// Every extension a plugin opens, with the dot.
    pub fn extensions(&self) -> Vec<String> {
        self.loaded
            .iter()
            .flat_map(|plugin| plugin.asset_editors.iter())
            .filter_map(|editor| editor.extensions().ok())
            .flatten()
            .map(|x| format!(".{x}"))
            .collect()
    }
}
