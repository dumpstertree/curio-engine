use crate::{Filler, Placed, PlacementFile, Space};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The maps of a space by name, worked out for a system that reads them, as a cover does.
#[derive(Debug, Clone, Default)]
pub struct SpaceMaps {
    maps: BTreeMap<String, Arc<Vec<f32>>>,
}

impl SpaceMaps {
    /// Those `names` has and no others, over a checked space. A later file's come before an earlier one's of the same name,
    /// any file's before the space's own, and those before the traces in `placed`.
    pub fn new(space: &Space, files: &[&PlacementFile], names: &[&str], seed: u64, placed: Option<&Placed>) -> SpaceMaps {
        let mut maps: BTreeMap<String, Arc<Vec<f32>>> = space
            .maps
            .iter()
            .filter(|x| names.contains(&x.0.as_str()))
            .map(|(name, x)| (name.clone(), Arc::new(x.clone())))
            .collect();
        let mut filler = Filler::default();
        for file in files {
            maps.extend(filler.maps_over(file, space, seed, names, placed));
        }
        for (name, trace) in placed.iter().flat_map(|x| &x.traces) {
            if trace.len() == space.squares() {
                maps.entry(name.clone()).or_insert(trace.clone());
            }
        }
        SpaceMaps { maps }
    }

    pub fn get(&self, name: &str) -> Option<Arc<Vec<f32>>> {
        self.maps.get(name).cloned()
    }
}
