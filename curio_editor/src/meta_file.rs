use crate::design::AssetLink;
use serde::{Deserialize, Serialize};

/// The sidecar of an asset (`foo.png.meta`), which moves with it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaFile {
    pub id: i16,
    pub included: bool,
    /// Set on what a design fetch writes and keeps up to date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<AssetLink>,
}

pub fn read_meta(asset_path: &str) -> Option<MetaFile> {
    let text = std::fs::read_to_string(format!("{asset_path}.meta")).ok()?;
    serde_yaml::from_str(&text).ok()
}

pub fn write_meta(asset_path: &str, meta: &MetaFile) -> Result<(), String> {
    let yaml = serde_yaml::to_string(meta).map_err(|e| e.to_string())?;
    std::fs::write(format!("{asset_path}.meta"), yaml).map_err(|e| e.to_string())
}

/// Reads the sidecar, or writes a new one with a random id.
pub fn get_or_create_meta(asset_path: &str) -> MetaFile {
    if let Some(existing) = read_meta(asset_path) {
        return existing;
    }
    let id = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(1)
        % 32767
        + 1) as i16;
    let meta = MetaFile { id, included: true, link: None };
    let _ = write_meta(asset_path, &meta);
    meta
}
