use design_core::maths::V3;

/// Where a point of a sheet is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Stand {
    /// What patterns of its place alone are read at, so that they run on round corners.
    pub place: V3,
    /// Where on the ground its maps are read, in front of a wall's foot.
    pub ground: [f32; 2],
    /// Metres along a face or round a column, and up it.
    pub along: f32,
    pub up: f32,
}
