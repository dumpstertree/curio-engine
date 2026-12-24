use crate::guarded::guard;
use crate::{AssetEditor, EngineLink, FacetRenderer, Guarded, GuardedRenderer};

/// Everything one plugin adds to the editor.
pub struct EditorPlugin {
    pub name: String,
    pub asset_editors: Vec<Box<dyn Guarded>>,
    pub facet_renderers: Vec<Box<dyn GuardedRenderer>>,
    pub engine: Option<EngineLink>,
}

impl EditorPlugin {
    pub fn new(name: &str) -> EditorPlugin {
        EditorPlugin {
            name: name.to_string(),
            asset_editors: vec![],
            facet_renderers: vec![],
            engine: None,
        }
    }

    pub fn asset_editor(mut self, editor: impl AssetEditor + 'static) -> EditorPlugin {
        self.asset_editors.push(Box::new(editor));
        self
    }

    pub fn facet_renderer(mut self, renderer: impl FacetRenderer + 'static) -> EditorPlugin {
        self.facet_renderers.push(Box::new(renderer));
        self
    }

    /// For a plugin that uses engine code: `.engine(curio_core::engine_stamp(), |x| curio_core::Services::set(x.cast()))`.
    pub fn engine(mut self, stamp: u64, set_services: fn(*const ())) -> EditorPlugin {
        self.engine = Some(EngineLink { stamp, set_services });
        self
    }
}

/// For `editor_plugin!`. Null when making the plugin panicked, as a panic must not leave the library.
pub fn start(make: impl FnOnce() -> EditorPlugin) -> *mut EditorPlugin {
    match guard(make) {
        Ok(plugin) => Box::into_raw(Box::new(plugin)),
        Err(_) => std::ptr::null_mut(),
    }
}
