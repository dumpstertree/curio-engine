use std::path::{Path, PathBuf};

/// The plugins that come with the engine: every `optional_systems/<system>_editor`. The editor knows them only by that name.
pub fn engine_plugins(engine: &Path) -> Vec<(String, PathBuf)> {
    let mut found: Vec<(String, PathBuf)> = std::fs::read_dir(engine.join("optional_systems"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| (entry.file_name().to_string_lossy().to_string(), entry.path()))
        .filter(|(name, folder)| name.ends_with("_editor") && folder.join("Cargo.toml").is_file())
        .collect();
    found.sort();
    found
}
