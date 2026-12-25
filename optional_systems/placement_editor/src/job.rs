use placement_core::{PlacementFile, Space};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// A space to fill: with the seed that is looked at first, then with those of the seeds strip.
pub struct Job {
    pub key: u64,
    /// Which opening of a file it is for, so a late result is not shown for the next one.
    pub opening: u64,
    pub file: Arc<PlacementFile>,
    pub space: Arc<Space>,
    /// The key and seed of what is looked at; none when only the strip is behind.
    pub main: Option<(u64, u64)>,
    pub strip: Vec<u64>,
    /// Set when the strip is not worth finishing.
    pub cancel: Arc<AtomicBool>,
}
