use crate::grow::maths::V3;

/// One cut along a stem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemPoint {
    pub position: V3,
    pub direction: V3,
    /// At right angles to `direction`; where round the stem its bark and side branches start.
    pub side: V3,
    pub radius: f32,
    /// 0 at its base, 1 at its tip.
    pub t: f32,
    /// How far wind swings it with its branch, from 0 to 1.
    pub swing: f32,
    /// What the stem's leaves turn their face to, as the wall under a climber; none for the sun.
    pub facing: Option<V3>,
}
