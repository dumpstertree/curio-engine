use curio_core::AssetCommon;
use piles::PieceModelAsset;
use piles_core::ModelMesh;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The project's `.glb` files: their names, and those the open pile uses, read again when they change.
#[derive(Default)]
pub struct Models {
    pub names: Vec<String>,
    listed: Option<PathBuf>,
    read: Vec<(String, Option<SystemTime>, ModelMesh)>,
}

impl Models {
    /// Lists the project's `.glb` files, once for each project unless `again`.
    pub fn list(&mut self, project: &Path, again: bool) {
        if !again && self.listed.as_deref() == Some(project) {
            return;
        }
        self.listed = Some(project.to_path_buf());
        self.names.clear();
        let mut folders = vec![(project.join("assets"), 0)];
        while let Some((folder, depth)) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() && depth < 8 {
                    folders.push((path, depth + 1));
                } else if path.extension().is_some_and(|x| x == "glb")
                    && let Ok(name) = path.strip_prefix(project)
                {
                    self.names.push(name.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        self.names.sort();
    }

    /// The models `names` give, and a number that changes with what is in them.
    pub fn get(&mut self, project: &Path, names: &[String]) -> (Vec<(String, ModelMesh)>, u64) {
        self.read.retain(|x| names.contains(&x.0));
        let mut version = 0u64;
        for name in names {
            let path = Some(project.join(name))
                .filter(|x| x.is_file())
                .unwrap_or_else(|| project.join("assets").join(name));
            let changed = std::fs::metadata(&path).and_then(|x| x.modified()).ok();
            if !self.read.iter().any(|x| x.0 == *name && x.1 == changed) {
                self.read.retain(|x| x.0 != *name);
                let model = std::fs::read(&path)
                    .map(|bits| PieceModelAsset::from_bits(&bits).model)
                    .unwrap_or_default();
                self.read.push((name.clone(), changed, model));
            }
            let seconds = changed
                .and_then(|x| x.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map_or(0, |x| x.as_nanos() as u64);
            version = version.wrapping_mul(31).wrapping_add(seconds);
        }
        let read = self
            .read
            .iter()
            .map(|(name, _, model)| (name.clone(), model.clone()))
            .collect();
        (read, version)
    }
}
