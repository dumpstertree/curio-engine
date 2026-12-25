use crate::{PlacementFile, Space};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Traces by name, each with a key that changes when it does.
pub type Traces = BTreeMap<String, (u64, Arc<Vec<f32>>)>;

/// What maps are worked out from.
#[derive(Clone, Copy)]
pub struct MapContext<'a> {
    pub file: &'a PlacementFile,
    pub space: &'a Space,
    pub space_key: u64,
    pub seed: u64,
    pub traces: &'a Traces,
    pub stopped: &'a dyn Fn() -> bool,
}
