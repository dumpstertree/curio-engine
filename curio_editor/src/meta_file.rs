use crate::design::AssetLink;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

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

/// Reads the sidecar, or writes a new one with an id no other asset of the project has.
pub fn get_or_create_meta(asset_path: &str) -> MetaFile {
    if let Some(existing) = read_meta(asset_path) {
        return existing;
    }
    let assets = asset_path
        .find("/assets/")
        .map(|at| &asset_path[..at + "/assets".len()]);
    let used = assets
        .map(|folder| metas(folder).into_iter().map(|(_, meta)| meta.id).collect())
        .unwrap_or_default();
    let meta = MetaFile {
        id: free_id(&used).unwrap_or(1),
        included: true,
        link: None,
    };
    let _ = write_meta(asset_path, &meta);
    meta
}

/// An asset id that is not in `used`: a game with the same id twice shows the wrong asset or does not build.
pub fn free_id(used: &HashSet<i16>) -> Option<i16> {
    // from anywhere in the range, so that two people who add assets rarely take the same
    let start = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |x| x.subsec_nanos() % 32767);
    (0..32767)
        .map(|i| ((start + i) % 32767 + 1) as i16)
        .find(|id| !used.contains(id))
}

/// Every asset below `folder` that has a meta, sorted so that of two with the same link the last by name always wins.
pub fn metas(folder: &str) -> Vec<(String, MetaFile)> {
    let mut found = vec![];
    let mut folders = vec![folder.to_string()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().is_ok_and(|x| x.is_dir()) {
                folders.push(path);
            } else if let Some(asset) = path.strip_suffix(".meta").filter(|x| Path::new(x).exists()) {
                found.extend(read_meta(asset).map(|meta| (asset.to_string(), meta)));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}
