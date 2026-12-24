use crate::plugins::PluginServices;
use crate::scene::DrawnScene;
use curio_core::engine_stamp;
use curio_editor_api::{Description, Drawing, EditorPlugin, GuardedRenderer, SceneObject};
use egui_wgpu::RenderState;
use std::path::Path;

/// A plugin that is running.
pub struct LoadedPlugin {
    // dropped first: its assets live in the services
    pub plugin: EditorPlugin,
    /// For one that uses engine code.
    pub services: Option<PluginServices>,
    // objects it panicked on and what it said, so it is not asked again every frame
    broken: Vec<(SceneObject, String)>,
}

impl LoadedPlugin {
    /// `gpu` is what the editor draws its window with.
    pub fn start(plugin: EditorPlugin, gpu: Option<&RenderState>) -> Result<LoadedPlugin, String> {
        let Some(engine) = plugin.engine else {
            return Ok(LoadedPlugin { plugin, services: None, broken: vec![] });
        };
        if engine.stamp != engine_stamp() {
            return Err("it was built with another version of the engine than this editor. Build the editor again".to_string());
        }
        let gpu = gpu.ok_or("it needs the GPU, which the editor could not open")?;
        let services = PluginServices::new(&gpu.device, &gpu.queue);
        (engine.set_services)(services.pointer());
        Ok(LoadedPlugin { plugin, services: Some(services), broken: vec![] })
    }

    /// Adds what it makes of the `objects` it knows to `scene`, and returns the others.
    pub fn draw(&mut self, objects: Vec<SceneObject>, time: f64, project: &Path, shown: Option<&str>, scene: &mut DrawnScene) -> Vec<SceneObject> {
        self.list_assets(project, shown);
        let mut left = objects;
        for renderer in &mut self.plugin.facet_renderers {
            let facets = match renderer.facets() {
                Ok(facets) => facets,
                Err(e) => {
                    scene.errors.push(format!("{}: {e}", self.plugin.name));
                    continue;
                }
            };
            let (mine, others): (Vec<_>, Vec<_>) = left.into_iter().partition(|x| facets.contains(&x.facet));
            left = others;
            let (drawn, drawing) = draw_unbroken(renderer.as_mut(), &mine, time, &mut self.broken);
            scene.add(&drawn, drawing);
            for object in &mine {
                if let Some((_, error)) = self.broken.iter().find(|(x, _)| is_same(x, object)) {
                    scene
                        .errors
                        .push(format!("{} could not draw {}: {error}", self.plugin.name, object.name));
                }
            }
            scene.facets.extend(facets);
        }
        left
    }

    /// What it says about `object`, if it knows its facet.
    pub fn describe(&mut self, object: &SceneObject, project: &Path, shown: Option<&str>) -> Option<Description> {
        self.list_assets(project, shown);
        let known = |x: &&mut Box<dyn GuardedRenderer>| x.facets().is_ok_and(|x| x.contains(&object.facet));
        let renderer = self.plugin.facet_renderers.iter_mut().find(known)?;
        if self.broken.iter().any(|(x, _)| is_same(x, object)) {
            return Some(Description::default());
        }
        Some(renderer.describe(object).unwrap_or_else(|error| {
            self.broken.push((object.clone(), error));
            Description::default()
        }))
    }

    fn list_assets(&mut self, project: &Path, shown: Option<&str>) {
        if let Some(services) = &mut self.services {
            if services.list(project, shown) {
                self.broken.clear();
            }
        }
    }

    pub fn forget_assets(&mut self) {
        self.broken.clear();
        if let Some(services) = &mut self.services {
            services.forget_assets();
        }
    }
}

/// One object that cannot be drawn must not hide the rest, so when drawing them together fails each is tried alone.
fn draw_unbroken(renderer: &mut dyn GuardedRenderer, objects: &[SceneObject], time: f64, broken: &mut Vec<(SceneObject, String)>) -> (Vec<SceneObject>, Drawing) {
    let unbroken = |broken: &[(SceneObject, String)]| -> Vec<SceneObject> {
        objects
            .iter()
            .filter(|object| !broken.iter().any(|(x, _)| is_same(x, object)))
            .cloned()
            .collect()
    };
    let good = unbroken(broken);
    let error = match renderer.draw(&good, time) {
        Ok(drawing) => return (good, drawing),
        Err(error) => error,
    };
    let known = broken.len();
    for object in &good {
        if let Err(error) = renderer.draw(std::slice::from_ref(object), time) {
            broken.push((object.clone(), error));
        }
    }
    if broken.len() > known {
        let good = unbroken(broken);
        if let Ok(drawing) = renderer.draw(&good, time) {
            return (good, drawing);
        }
    }
    broken.extend(good.into_iter().map(|x| (x, error.clone())));
    (vec![], Drawing::default())
}

/// Moving an object does not mend it.
fn is_same(a: &SceneObject, b: &SceneObject) -> bool {
    a.facet == b.facet && a.fields == b.fields
}
