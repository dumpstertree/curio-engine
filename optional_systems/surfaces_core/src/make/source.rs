use crate::make::own_map::OwnMap;
use std::sync::Arc;

/// What a `needs` or `likes` reads.
#[derive(Debug, Clone)]
pub enum Source {
    Own(OwnMap),
    Map(Arc<Vec<f32>>),
}
