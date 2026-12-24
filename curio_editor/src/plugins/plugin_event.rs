use std::path::PathBuf;

/// What the building thread tells the editor.
pub enum PluginEvent {
    /// A plugin's folder, and its library or why there is none.
    Built(String, Result<PathBuf, String>),
}
