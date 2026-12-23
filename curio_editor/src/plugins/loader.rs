use curio_editor_api::EditorPlugin;
use libloading::{Library, Symbol};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Loads a plugin's library, for good: egui and the plugin's own threads may keep pointing into it.
pub fn load(library: &Path) -> Result<EditorPlugin, String> {
    // the system hands out a library it has loaded before by its file, so a rebuilt one needs a file of its own
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let name = library.file_name().unwrap_or_default().to_string_lossy();
    let copy = std::env::temp_dir().join(format!("curio-plugin-{}-{}-{name}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    std::fs::copy(library, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    let loaded = unsafe { Library::new(&copy) };
    // where the system allows it: a loaded library no longer needs its file
    let _ = std::fs::remove_file(&copy);
    let loaded: &'static Library = Box::leak(Box::new(loaded.map_err(|e| e.to_string())?));

    let stamp = unsafe {
        loaded
            .get::<extern "C" fn() -> u64>(b"curio_editor_stamp")
            .map(|f| f())
    };
    match stamp {
        Err(_) => return Err("it has no curio_editor_api::editor_plugin!(...)".to_string()),
        Ok(stamp) if stamp != curio_editor_api::stamp() => {
            let engine = Path::new(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .unwrap_or(Path::new("?"));
            return Err(format!(
                "it was built with a different version of curio_editor_api. This editor was built from {}: point the plugin's Cargo.toml there, or build the editor from the engine the plugin uses",
                engine.display()
            ));
        }
        Ok(_) => {}
    }
    let plugin = unsafe {
        let start: Symbol<extern "C" fn() -> *mut EditorPlugin> = loaded
            .get(b"curio_editor_plugin")
            .map_err(|e| e.to_string())?;
        start()
    };
    if plugin.is_null() {
        return Err("it panicked while starting".to_string());
    }
    Ok(unsafe { *Box::from_raw(plugin) })
}
