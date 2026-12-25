use covers_core::Fix;
use placement_core::{EMPTY_SPACE, Placed, PlacementFile, Space, sample_space, sample_spaces};
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

/// The space the cover is tried on: one of placement's samples or a `.space` file of the project, with what the cover's
/// placement leaves on it.
pub struct Spaces {
    /// The sample's or the file's name.
    pub name: String,
    // what was read, and when the file was last changed
    read: Option<(String, Option<SystemTime>, Arc<Space>, Vec<Fix>)>,
    placed: Option<(u64, Arc<Placed>)>,
}

impl Default for Spaces {
    fn default() -> Spaces {
        Spaces {
            name: EMPTY_SPACE.to_string(),
            read: None,
            placed: None,
        }
    }
}

impl Spaces {
    /// The space, and what was wrong with its file; the empty field when it cannot be opened.
    pub fn get(&mut self, project: &Path) -> (Arc<Space>, Vec<Fix>) {
        let path = project.join(&self.name);
        let changed = std::fs::metadata(&path).and_then(|x| x.modified()).ok();
        if let Some(x) = self
            .read
            .as_ref()
            .filter(|x| x.0 == self.name && x.1 == changed)
        {
            return (x.2.clone(), x.3.clone());
        }
        let (space, fixes) = match sample_space(&self.name) {
            Some(x) => (x, vec![]),
            None => match std::fs::read_to_string(&path) {
                Ok(text) => {
                    let (space, fixes) = Space::read(&text);
                    (space, fixes.into_iter().map(|x| Fix::new(&x.at, x.what)).collect())
                }
                Err(e) => (sample_space(EMPTY_SPACE).unwrap_or(Space::new(40, 40, 1.0)), vec![Fix::new(&self.name, format!("could not be opened ({e}); showing the empty field"))]),
            },
        };
        let space = Arc::new(space);
        self.read = Some((self.name.clone(), changed, space.clone(), fixes.clone()));
        self.placed = None;
        (space, fixes)
    }

    /// What `placement` puts on `space`, for the traces it leaves. `key` changes when either does.
    pub fn placed(&mut self, placement: &PlacementFile, space: &Space, key: u64) -> Arc<Placed> {
        if let Some((_, placed)) = self.placed.as_ref().filter(|x| x.0 == key) {
            return placed.clone();
        }
        let placed = Arc::new(placement.place(space, 1));
        self.placed = Some((key, placed.clone()));
        placed
    }

    /// The samples, then the project's files.
    pub fn names(files: &[String]) -> Vec<String> {
        let samples = sample_spaces().into_iter().map(|x| x.0.to_string());
        samples.chain(files.iter().cloned()).collect()
    }
}
