use crate::manifest_entry::ManifestEntry;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct AssetManifest {
    #[serde(default)]
    pub manifest: Vec<ManifestEntry>,
}

pub fn assets_root(project_root: &str) -> String {
    format!("{project_root}/assets")
}

pub fn read_manifest(project_root: &str) -> Vec<ManifestEntry> {
    let Ok(text) = std::fs::read_to_string(format!("{project_root}/asset.manifest")) else { return Vec::new() };
    serde_yaml::from_str::<AssetManifest>(&text)
        .map(|m| m.manifest)
        .unwrap_or_default()
}
