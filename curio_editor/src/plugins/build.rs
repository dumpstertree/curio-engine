use curio_core::Project;
use curio_editor_api::EGUI_BUILD;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Builds the plugin in `folder` and returns its library. Blocks, so not for the UI thread; quick when nothing changed.
pub fn build(folder: &Path) -> Result<PathBuf, String> {
    let manifest = folder.join("Cargo.toml");
    if !manifest.is_file() {
        return Err(format!("{} does not exist", manifest.display()));
    }
    // cargo reads the paths in the manifest before it follows links, and names its packages by their full path
    let folder = &folder.canonicalize().map_err(|e| e.to_string())?;
    let manifest = folder.join("Cargo.toml");
    let output = Command::new("cargo")
        .args(["build", "--release", "--manifest-path"])
        .arg(&manifest)
        .output()
        .map_err(|e| format!("could not run cargo: {e}"))?;
    if !output.status.success() {
        return Err(errors(&String::from_utf8_lossy(&output.stderr)));
    }
    if let Some(difference) = find_difference(EGUI_BUILD, &egui_build(folder)?) {
        return Err(difference);
    }
    let package = Project {
        name: String::new(),
        project_path: folder.to_string_lossy().to_string(),
        build_args: vec!["--release".to_string()],
    };
    package.library()
}

/// What cargo printed from its first error on.
fn errors(output: &str) -> String {
    let start = if output.starts_with("error") { Some(0) } else { output.find("\nerror").map(|i| i + 1) };
    output[start.unwrap_or(0)..].trim().to_string()
}

/// Each egui crate in the package's build with its version and features, as in `EGUI_BUILD`.
pub fn egui_build(folder: &Path) -> Result<Vec<(String, String)>, String> {
    let output = Command::new("cargo")
        .args(["tree", "--edges", "normal", "--prefix", "none", "--format", "{p}\t{f}", "--manifest-path"])
        .arg(folder.join("Cargo.toml"))
        .output()
        .map_err(|e| format!("could not run cargo: {e}"))?;
    if !output.status.success() {
        return Err(errors(&String::from_utf8_lossy(&output.stderr)));
    }
    let names = EGUI_BUILD
        .iter()
        .filter_map(|(package, _)| package.split(' ').next());
    let names: Vec<&str> = names.collect();
    let mut found: Vec<(String, String)> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(package, _)| names.contains(&package.split(' ').next().unwrap_or_default()))
        // a package shown before is marked with a star
        .map(|(package, features)| (package.to_string(), features.trim_end_matches("(*)").trim().to_string()))
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

/// Why a plugin with this egui must not be loaded: its idea of egui's types in memory would be another one, and crash the editor.
pub fn find_difference(editor: &[(&str, &str)], plugin: &[(String, String)]) -> Option<String> {
    for (package, features) in plugin {
        let same = editor.iter().any(|(p, f)| p == package && f == features);
        if !same {
            let name = package.split(' ').next().unwrap_or_default();
            let expected = editor
                .iter()
                .find(|(p, _)| p.split(' ').next() == Some(name));
            let (p, f) = expected.copied().unwrap_or_default();
            return Some(format!("it is built with {package} ({features}), and the editor with {p} ({f}). Draw with curio_editor_api::egui, and take no features of egui yourself"));
        }
    }
    plugin
        .is_empty()
        .then(|| "it does not depend on curio_editor_api".to_string())
}
