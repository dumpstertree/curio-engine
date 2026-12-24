use crate::plugins::{build, engine_plugins, load, LoadedPlugin, PluginEntry, PluginEvent, PluginList, PluginSettings, PluginState, TrustedProjects};
use crate::scene::DrawnScene;
use curio_editor_api::{AssetPreview, Description, Guarded, SceneObject};
use egui_wgpu::RenderState;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

/// The plugins of the editor while a project is open: the engine's and the project's own.
pub struct PluginHost {
    /// The project's come first, so they can take the place of one of the engine's.
    pub plugins: Vec<PluginEntry>,
    /// Why the project's plugins are not listed, if they are not.
    pub list_error: Option<String>,
    /// The user was asked and said not now.
    pub declined: bool,
    pub window_open: bool,
    project: PathBuf,
    engine: Option<PathBuf>,
    trusted: TrustedProjects,
    settings: PluginSettings,
    gpu: Option<RenderState>,
    job: Option<Receiver<PluginEvent>>,
    busy: bool,
}

impl PluginHost {
    /// `engine` is where the engine's plugins are and `data` the folder of the user's own settings.
    pub fn new(project: &str, engine: Option<PathBuf>, data: &Path, gpu: Option<RenderState>) -> PluginHost {
        let mut host = PluginHost {
            plugins: vec![],
            list_error: None,
            declined: false,
            window_open: false,
            project: PathBuf::from(project),
            engine,
            trusted: TrustedProjects::load(&data.join("trusted_projects.yaml")),
            settings: PluginSettings::load(&data.join("plugins.yaml")),
            gpu,
            job: None,
            busy: false,
        };
        host.read_list();
        host
    }

    /// Lists the plugins there are now, keeping the ones that were loaded until they are built again.
    fn read_list(&mut self) {
        let mut before = std::mem::take(&mut self.plugins);
        self.list_error = None;
        if self.project.as_os_str().is_empty() {
            return;
        }
        match PluginList::read(&self.project) {
            Ok(list) => {
                for folder in list.editor_plugins {
                    self.plugins
                        .push(PluginEntry::new(true, &folder, self.project.join(&folder)));
                }
            }
            Err(e) => self.list_error = Some(e),
        }
        for (name, folder) in self.engine.iter().flat_map(|x| engine_plugins(x)) {
            self.plugins.push(PluginEntry::new(false, &name, folder));
        }
        for entry in &mut self.plugins {
            let key = entry.key();
            if !self.settings.is_on(&self.project, &key) {
                entry.state = PluginState::Off;
            } else if let Some(old) = before.iter_mut().find(|x| x.key() == key) {
                entry.loaded = old.loaded.take();
            }
        }
    }

    /// Whether the user still has to say that this project's plugins may run. Nothing of them is built or loaded before.
    pub fn needs_permission(&self) -> bool {
        self.plugins.iter().any(|x| x.of_project && x.is_on()) && !self.trusted.contains(&self.project)
    }

    pub fn allow(&mut self) {
        // when it cannot be saved the user is asked again the next time, which is no reason to stop now
        if let Err(e) = self.trusted.add(&self.project) {
            eprintln!("[plugins] trusted projects could not be saved: {e}");
        }
        self.declined = false;
    }

    pub fn is_building(&self) -> bool {
        self.busy
    }

    /// Builds all plugins again and loads what comes out. The ones in use stay until then.
    pub fn reload(&mut self) {
        if self.job.is_none() {
            self.read_list();
            self.declined = false;
        }
    }

    /// Switches a plugin on or off for this project, at once and for the next time it is opened.
    pub fn set_on(&mut self, index: usize, on: bool) {
        let Some(entry) = self.plugins.get_mut(index).filter(|x| x.is_on() != on) else { return };
        let key = entry.key();
        entry.loaded = None;
        entry.state = if on { PluginState::Waiting } else { PluginState::Off };
        if on && entry.of_project {
            self.declined = false;
        }
        if let Err(e) = self.settings.set(&self.project, &key, on) {
            eprintln!("[plugins] the settings could not be saved: {e}");
        }
    }

    /// Loads what was built and builds what waits for it. True when nothing is left to do.
    pub fn tick(&mut self) -> bool {
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(PluginEvent::Built(key, library)) => {
                    self.job = None;
                    self.built(&key, library);
                }
                Err(TryRecvError::Empty) => return false,
                // the thread ended without an answer
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    for entry in self
                        .plugins
                        .iter_mut()
                        .filter(|x| x.state == PluginState::Building)
                    {
                        entry.state = PluginState::Failed("the build stopped".to_string());
                    }
                }
            }
        }
        let allowed = !self.needs_permission();
        let next = self
            .plugins
            .iter_mut()
            .find(|x| x.state == PluginState::Waiting && (allowed || !x.of_project));
        let Some(entry) = next else { return std::mem::take(&mut self.busy) };
        self.busy = true;
        entry.state = PluginState::Building;
        let (tx, rx) = std::sync::mpsc::channel();
        self.job = Some(rx);
        let (key, folder) = (entry.key(), entry.folder.clone());
        std::thread::spawn(move || {
            let library = build(&folder);
            tx.send(PluginEvent::Built(key, library)).ok();
        });
        false
    }

    fn built(&mut self, key: &str, library: Result<PathBuf, String>) {
        // it may have been switched off in the meantime, or off and on, and then it is built again
        let entry = self
            .plugins
            .iter_mut()
            .find(|x| x.key() == key && x.state == PluginState::Building);
        let Some(entry) = entry else { return };
        let plugin = library
            .and_then(|library| load(&library))
            .and_then(|plugin| LoadedPlugin::start(plugin, self.gpu.as_ref()));
        match plugin {
            Ok(plugin) => {
                entry.loaded = Some(plugin);
                entry.state = PluginState::Loaded;
            }
            Err(e) => {
                entry.loaded = None;
                entry.state = PluginState::Failed(e);
            }
        }
    }

    /// The plugins that could not be loaded, and why.
    pub fn failed(&self) -> Vec<(String, String)> {
        let list = self
            .list_error
            .iter()
            .map(|e| ("The project file".to_string(), e.clone()));
        let plugins = self.plugins.iter().filter_map(|x| match &x.state {
            PluginState::Failed(e) => Some((x.title.clone(), e.clone())),
            _ => None,
        });
        list.chain(plugins).collect()
    }

    fn loaded(&self) -> impl Iterator<Item = &LoadedPlugin> {
        self.plugins.iter().filter_map(|x| x.loaded.as_ref())
    }

    fn loaded_mut(&mut self) -> impl Iterator<Item = &mut LoadedPlugin> {
        self.plugins.iter_mut().filter_map(|x| x.loaded.as_mut())
    }

    pub fn names(&self) -> Vec<&str> {
        self.loaded().map(|x| x.plugin.name.as_str()).collect()
    }

    /// The editor for files that end in `extension`, which has its dot as in `fs_ops::file_ext`.
    pub fn asset_editor(&mut self, extension: &str) -> Option<&mut (dyn Guarded + 'static)> {
        let extension = extension.trim_start_matches('.').to_lowercase();
        if extension.is_empty() {
            return None;
        }
        self.loaded_mut()
            .flat_map(|x| x.plugin.asset_editors.iter_mut())
            .find(|editor| {
                editor
                    .extensions()
                    .is_ok_and(|list| list.contains(&extension))
            })
            .map(|editor| editor.as_mut())
    }

    /// Every extension a plugin opens, with the dot.
    pub fn extensions(&self) -> Vec<String> {
        self.loaded()
            .flat_map(|x| x.plugin.asset_editors.iter())
            .filter_map(|editor| editor.extensions().ok())
            .flatten()
            .map(|x| format!(".{x}"))
            .collect()
    }

    /// The files plugins offer to start a new asset from: by extension, each one's name and text.
    pub fn starting_points(&self) -> Vec<(String, Vec<(String, String)>)> {
        let mut out = vec![];
        for editor in self.loaded().flat_map(|x| x.plugin.asset_editors.iter()) {
            let (Ok(extensions), Ok(files)) = (editor.extensions(), editor.starting_points()) else { continue };
            if let (Some(extension), false) = (extensions.first(), files.is_empty()) {
                out.push((extension.clone(), files));
            }
        }
        out
    }

    /// How files that end in `extension`, with its dot, are shown in 3D.
    pub fn preview(&self, extension: &str) -> Option<AssetPreview> {
        let extension = extension.trim_start_matches('.').to_lowercase();
        self.loaded()
            .flat_map(|x| x.plugin.facet_renderers.iter())
            .filter_map(|renderer| renderer.previews().ok())
            .flatten()
            .find(|x| x.extension == extension)
    }

    /// What the plugins make of `objects`. Each facet is drawn by the first plugin that knows it. `shown` is the file
    /// being looked at, which may be too new for the manifest, and `time` in seconds is what moving things go by.
    pub fn draw(&mut self, objects: Vec<SceneObject>, time: f64, shown: Option<&str>) -> DrawnScene {
        let project = self.project.clone();
        let mut scene = DrawnScene::default();
        let mut left = objects;
        for loaded in self.loaded_mut() {
            left = loaded.draw(left, time, &project, shown, &mut scene);
        }
        scene
    }

    /// What the plugin that draws `object` says about it.
    pub fn describe(&mut self, object: &SceneObject, shown: Option<&str>) -> Description {
        let project = self.project.clone();
        self.loaded_mut()
            .find_map(|loaded| loaded.describe(object, &project, shown))
            .unwrap_or_default()
    }

    /// Reads every asset from disk again.
    pub fn forget_assets(&mut self) {
        for loaded in self.loaded_mut() {
            loaded.forget_assets();
        }
    }

    /// What the plugins' engine code warned about, by plugin.
    pub fn drain_logs(&self) -> Vec<(String, curio_core::Severity, String)> {
        self.loaded()
            .filter_map(|x| Some((&x.plugin.name, x.services.as_ref()?)))
            .flat_map(|(name, services)| {
                services
                    .drain_log()
                    .into_iter()
                    .map(move |(severity, text)| (name.clone(), severity, text))
            })
            .collect()
    }
}
