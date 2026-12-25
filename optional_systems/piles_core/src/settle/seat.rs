use crate::Hold;
use crate::shape::rolls::Rolls;
use crate::shape::solid::Solid;
use design_core::maths::V3;

/// A piece where it has come to rest.
#[derive(Debug, Clone)]
pub struct Seat {
    /// Its design's place in the file.
    pub piece: usize,
    pub rolls: Rolls,
    pub size: f32,
    /// Where the middle of `solid` is, and its axes there, one long.
    pub middle: V3,
    pub axes: [V3; 3],
    pub solid: Solid,
    pub low: V3,
    pub high: V3,
    pub model: Option<String>,
    pub holds: Vec<Hold>,
    pub touching: f32,
}

impl Seat {
    /// Where the point `p` of a solid of this piece is in the pile.
    pub fn place(&self, p: V3) -> V3 {
        let [x, y, z] = self.axes;
        [0, 1, 2].map(|i| self.middle[i] + (x[i] * p[0] + y[i] * p[1] + z[i] * p[2]) * self.size)
    }
}
