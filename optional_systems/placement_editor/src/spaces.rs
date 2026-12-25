use placement_core::{EMPTY_SPACE, Fix, PlacementFile, Space, StandIn, noise_map, sample_space, sample_spaces};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// The space a file is tried on: a sample or a `.space` file of the project, with what stands in for the game's maps.
#[derive(Default)]
pub struct Spaces {
    // the name, when the file was last changed, and what was read
    read: Option<(String, Option<SystemTime>, Space, Vec<Fix>)>,
    ready: Option<(String, Arc<Space>)>,
    files: Vec<String>,
}

// folders deep a `.space` is looked for
const DEEPEST: usize = 8;

impl Spaces {
    /// The space `file` asks for; the empty field when there is none of that name.
    pub fn get(&mut self, file: &PlacementFile, project: &Path) -> Arc<Space> {
        let name = if file.space.is_empty() { EMPTY_SPACE } else { file.space.as_str() };
        let changed = std::fs::metadata(project.join(name))
            .and_then(|x| x.modified())
            .ok();
        if self
            .read
            .as_ref()
            .is_none_or(|x| x.0 != name || x.1 != changed)
        {
            let (space, fixes) = match sample_space(name) {
                Some(x) => (x, vec![]),
                None => match std::fs::read_to_string(project.join(name)) {
                    Ok(text) => Space::read(&text),
                    Err(e) => (sample_space(EMPTY_SPACE).unwrap_or(Space::new(40, 40, 1.0)), vec![Fix::new(name, format!("could not be opened ({e}); showing the empty field"))]),
                },
            };
            self.read = Some((name.to_string(), changed, space, fixes));
            self.ready = None;
        }
        let Some((_, _, space, _)) = &self.read else { return Arc::new(Space::new(40, 40, 1.0)) };
        let missing: Vec<(&String, &StandIn)> = file
            .stand_ins
            .iter()
            .filter(|x| !space.maps.contains_key(x.0))
            .collect();
        let key = format!("{missing:?}");
        if let Some((_, ready)) = self.ready.as_ref().filter(|x| x.0 == key) {
            return ready.clone();
        }
        let mut space = space.clone();
        for (name, stand_in) in missing {
            let values = match stand_in {
                StandIn::Value(x) => vec![*x; space.squares()],
                StandIn::Noise(size) => noise_map(&space, *size, 1),
            };
            space.maps.insert(name.clone(), values);
        }
        let space = Arc::new(space);
        self.ready = Some((key, space.clone()));
        space
    }

    /// What was wrong with the space's own file.
    pub fn fixes(&self) -> &[Fix] {
        self.read
            .as_ref()
            .map(|x| x.3.as_slice())
            .unwrap_or_default()
    }

    /// Whether the space itself has the map, and not a stand-in.
    pub fn supplies(&self, map: &str) -> bool {
        self.read
            .as_ref()
            .is_some_and(|x| x.2.maps.contains_key(map))
    }

    /// Looks for the project's `.space` files again.
    pub fn list(&mut self, project: &Path) {
        self.files.clear();
        find(&project.join("assets"), project, 0, &mut self.files);
        self.files.sort();
    }

    /// The samples, then the project's files.
    pub fn names(&self) -> Vec<String> {
        let samples = sample_spaces().into_iter().map(|x| x.0.to_string());
        samples.chain(self.files.iter().cloned()).collect()
    }

    /// Saves the space, without stand-ins, as a new `.space` beside the open file. Its path in the project.
    pub fn save_copy(&mut self, beside: &Path, project: &Path) -> Result<String, String> {
        let Some((name, _, space, _)) = &self.read else { return Err("there is no space yet".to_string()) };
        let base = Path::new(name)
            .file_stem()
            .map(|x| x.to_string_lossy().to_lowercase().replace(' ', "_"))
            .unwrap_or("space".to_string());
        let folder = beside
            .parent()
            .filter(|x| x.is_dir())
            .map_or(project.join("assets"), PathBuf::from);
        let path = (1..)
            .map(|n| folder.join(if n == 1 { format!("{base}.space") } else { format!("{base}_{n}.space") }))
            .find(|x| !x.exists())
            .ok_or("there is no free name")?;
        std::fs::write(&path, space.write()).map_err(|e| e.to_string())?;
        self.list(project);
        let path = path
            .strip_prefix(project)
            .map_err(|_| "it was saved outside the project".to_string())?;
        Ok(path.to_string_lossy().replace('\\', "/"))
    }
}

fn find(folder: &Path, project: &Path, depth: usize, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        // links are not followed, which could go round for ever
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() && depth < DEEPEST {
            find(&path, project, depth + 1, out);
        } else if path.extension().is_some_and(|x| x == "space") {
            if let Ok(x) = path.strip_prefix(project) {
                out.push(x.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}
