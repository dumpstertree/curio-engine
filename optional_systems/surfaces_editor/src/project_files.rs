use curio_core::AssetCommon;
use design_assets::{ModelMeshAsset, PictureAsset};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use surfaces_core::placement_core::PlacementFile;
use surfaces_core::{ModelMesh, Picture};

// folders deep a file is looked for
const DEEPEST: usize = 8;

type Read<T> = Vec<(String, Option<SystemTime>, T)>;

/// The project's files a surface can name, and those the open one does, read again when they change.
#[derive(Default)]
pub struct ProjectFiles {
    pub models: Vec<String>,
    pub pictures: Vec<String>,
    pub placements: Vec<String>,
    pub spaces: Vec<String>,
    listed: Option<PathBuf>,
    read_models: Read<ModelMesh>,
    read_pictures: Read<Picture>,
    read_placements: Read<Option<Arc<PlacementFile>>>,
}

impl ProjectFiles {
    /// Lists the project's files, once for each project unless `again`.
    pub fn list(&mut self, project: &Path, again: bool) {
        if !again && self.listed.as_deref() == Some(project) {
            return;
        }
        self.listed = Some(project.to_path_buf());
        for list in [&mut self.models, &mut self.pictures, &mut self.placements, &mut self.spaces] {
            list.clear();
        }
        let mut folders = vec![(project.join("assets"), 0)];
        while let Some((folder, depth)) = folders.pop() {
            for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                // links are not followed, which could go round for ever
                if entry.file_type().is_ok_and(|x| x.is_dir()) {
                    if depth < DEEPEST {
                        folders.push((path, depth + 1));
                    }
                    continue;
                }
                let list = match path.extension().and_then(|x| x.to_str()) {
                    Some("glb") => &mut self.models,
                    Some("png" | "jpg" | "jpeg") => &mut self.pictures,
                    Some("placement") => &mut self.placements,
                    Some("space") => &mut self.spaces,
                    _ => continue,
                };
                if let Ok(name) = path.strip_prefix(project) {
                    list.push(name.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        for list in [&mut self.models, &mut self.pictures, &mut self.placements, &mut self.spaces] {
            list.sort();
        }
    }

    pub fn models(&mut self, project: &Path, names: &[String]) -> (Vec<(String, ModelMesh)>, u64) {
        get(&mut self.read_models, project, names, |bits| ModelMeshAsset::from_bits(&bits).model)
    }

    pub fn pictures(&mut self, project: &Path, names: &[String]) -> (Vec<(String, Picture)>, u64) {
        get(&mut self.read_pictures, project, names, |bits| PictureAsset::from_bits(&bits).picture)
    }

    /// The placement called `name`; none when it is not there.
    pub fn placement(&mut self, project: &Path, name: &str) -> (Option<Arc<PlacementFile>>, u64) {
        if name.is_empty() {
            return (None, 0);
        }
        let (mut list, version) = get(&mut self.read_placements, project, &[name.to_string()], |bits| Some(Arc::new(PlacementFile::read(&String::from_utf8_lossy(&bits)).0)));
        (list.pop().and_then(|x| x.1), version)
    }
}

/// The path of the file a design calls `name`: from the project's folder, or from its assets.
pub fn path_of(project: &Path, name: &str) -> PathBuf {
    Some(project.join(name))
        .filter(|x| x.is_file())
        .unwrap_or_else(|| project.join("assets").join(name))
}

// what the files `names` hold, and a number that changes with it
fn get<T: Clone + Default>(kept: &mut Read<T>, project: &Path, names: &[String], read: impl Fn(Vec<u8>) -> T) -> (Vec<(String, T)>, u64) {
    kept.retain(|x| names.contains(&x.0));
    let mut version = 0u64;
    let mut out = vec![];
    for name in names {
        let path = path_of(project, name);
        let changed = std::fs::metadata(&path).and_then(|x| x.modified()).ok();
        if !kept.iter().any(|x| x.0 == *name && x.1 == changed) {
            kept.retain(|x| x.0 != *name);
            kept.push((name.clone(), changed, std::fs::read(&path).map(&read).unwrap_or_default()));
        }
        let seconds = changed
            .and_then(|x| x.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map_or(0, |x| x.as_nanos() as u64);
        version = version.wrapping_mul(31).wrapping_add(seconds);
        if let Some(x) = kept.iter().find(|x| x.0 == *name) {
            out.push((name.clone(), x.2.clone()));
        }
    }
    (out, version)
}
