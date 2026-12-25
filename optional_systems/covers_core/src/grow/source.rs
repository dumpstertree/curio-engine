use std::sync::Arc;

/// What a `needs` or `likes` reads: a pattern by its place in the file, or a map of the ground.
#[derive(Debug, Clone)]
pub enum Source {
    Pattern(usize),
    Map(Arc<Vec<f32>>),
}
