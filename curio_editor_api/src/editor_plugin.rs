use crate::guarded::guard;
use crate::{AssetEditor, Guarded};

/// Everything one plugin adds to the editor.
pub struct EditorPlugin {
    pub name: String,
    pub asset_editors: Vec<Box<dyn Guarded>>,
}

impl EditorPlugin {
    pub fn new(name: &str) -> EditorPlugin {
        EditorPlugin { name: name.to_string(), asset_editors: vec![] }
    }

    pub fn asset_editor(mut self, editor: impl AssetEditor + 'static) -> EditorPlugin {
        self.asset_editors.push(Box::new(editor));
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
