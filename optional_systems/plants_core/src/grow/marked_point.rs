use crate::grow::maths::V3;

/// A point marked on the plant to hang things from, such as a branch tip.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkedPoint {
    /// The layer it is on, by id.
    pub layer: String,
    /// `tip` for a stem's end.
    pub kind: String,
    pub position: V3,
    pub direction: V3,
}
