use crate::grow::maths::{V3, len, sub};

/// A box or ball that stems bend round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    pub centre: V3,
    /// Half its size along each axis; for a ball, its radius in the first.
    pub half: V3,
    pub ball: bool,
}

impl Obstacle {
    pub fn contains(&self, p: V3, margin: f32) -> bool {
        let d = sub(p, self.centre);
        if self.ball { len(d) < self.half[0] + margin } else { (0..3).all(|i| d[i].abs() < self.half[i] + margin) }
    }
}
