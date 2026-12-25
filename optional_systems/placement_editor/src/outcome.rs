use placement_core::{Placed, PlacementFile, Space};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A filled space, with what it was filled from.
#[derive(Clone)]
pub struct Outcome {
    /// Of the file, space and seed it was asked for with.
    pub key: u64,
    pub opening: u64,
    pub seed: u64,
    pub file: Arc<PlacementFile>,
    pub space: Arc<Space>,
    pub placed: Arc<Placed>,
    /// The file's maps before any rule, for a file that has no rules yet.
    pub maps: BTreeMap<String, Arc<Vec<f32>>>,
    pub seconds: f32,
}
