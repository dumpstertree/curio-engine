use std::collections::HashMap;

/// The things of one spacing, by the bucket they stand in.
pub struct TakenGrid {
    pub spacing: f32,
    pub bucket: f32,
    pub all: Vec<usize>,
    pub buckets: HashMap<(i32, i32), Vec<usize>>,
}
