use std::cmp::Ordering;

/// A square and how far it is, the nearest first in a heap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub distance: f32,
    pub square: usize,
}

impl Eq for Reach {}

impl Ord for Reach {
    fn cmp(&self, other: &Reach) -> Ordering {
        other
            .distance
            .total_cmp(&self.distance)
            .then(other.square.cmp(&self.square))
    }
}

impl PartialOrd for Reach {
    fn partial_cmp(&self, other: &Reach) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
