use crate::asset_manifest::read_manifest;
use curio_core::{AssetCache, AssetDatabase, AssetDatabaseListing, AssetPipeline, Gpu, Logger, Services, Severity};
use egui_wgpu::wgpu::{Device, Queue};
use std::path::Path;

// the engine's own ids are -100 to -500, a project's are positive
const UNLISTED: i16 = -1000;

/// What one plugin's copy of the engine works with. Each has its own, as an asset one plugin made is of no use to another.
pub struct PluginServices {
    // the Services points into these boxes, so only their contents are ever replaced
    services: Box<Services>,
    assets: Box<AssetPipeline>,
    logger: Box<Logger>,
    _device: Box<Device>,
    _queue: Box<Queue>,
    // ids and paths as last given to `list`
    listed: Vec<(i16, String)>,
}

impl PluginServices {
    pub fn new(device: &Device, queue: &Queue) -> PluginServices {
        let device = Box::new(device.clone());
        let queue = Box::new(queue.clone());
        let mut logger = Box::new(Logger::new(Severity::Warning));
        let mut assets = Box::new(AssetPipeline::new(AssetCache::new(100), AssetDatabase::new()));
        let services = Box::new(Services {
            assets: assets.as_mut() as *mut AssetPipeline,
            logger: logger.as_mut() as *mut Logger,
            gpu: Gpu {
                device: device.as_ref() as *const Device as *const (),
                queue: queue.as_ref() as *const Queue as *const (),
                capture_texture: std::ptr::null(),
                capture_width: 1,
                capture_height: 1,
            },
            fixed_delta_time: 0.0,
        });
        PluginServices {
            services,
            assets,
            logger,
            _device: device,
            _queue: queue,
            listed: vec![],
        }
    }

    pub fn pointer(&self) -> *const () {
        self.services.as_ref() as *const Services as *const ()
    }

    /// Makes the project's assets known by their paths, and `shown` when the manifest does not have it yet. They are read
    /// when a plugin asks for them, from the working directory, which is the project's folder. True when they changed.
    pub fn list(&mut self, project: &Path, shown: Option<&str>) -> bool {
        let mut assets: Vec<(i16, String)> = read_manifest(&project.to_string_lossy())
            .into_iter()
            .map(|x| (x.id, x.uri))
            .collect();
        if let Some(shown) = shown.filter(|shown| assets.iter().all(|(_, uri)| uri != shown)) {
            assets.push((UNLISTED, shown.to_string()));
        }
        if assets == self.listed {
            return false;
        }
        let mut database = AssetDatabase::new();
        for (id, uri) in &assets {
            // the engine looks for local files in assets/
            let file = uri
                .strip_prefix("assets/")
                .map_or_else(|| format!("../{uri}"), str::to_string);
            database.append_listing(uri.clone(), *id, AssetDatabaseListing::Local(file));
        }
        *self.assets = AssetPipeline::new(AssetCache::new(100), database);
        self.listed = assets;
        true
    }

    /// Reads every asset again when it is next asked for.
    pub fn forget_assets(&mut self) {
        self.listed.clear();
        *self.assets = AssetPipeline::new(AssetCache::new(100), AssetDatabase::new());
    }

    /// What the plugin's engine code warned about since the last call.
    pub fn drain_log(&self) -> Vec<(Severity, String)> {
        self.logger.drain()
    }
}
