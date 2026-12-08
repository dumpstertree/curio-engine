/// The parent a shape is placed in: its page-space centre, size, and clockwise turn in degrees.
#[derive(Clone, Copy)]
pub struct ParentBox {
    pub center: (f64, f64),
    pub size: (f64, f64),
    pub rotation: f64,
}

impl ParentBox {
    /// The page root: shapes keep their page coordinates.
    pub const PAGE: ParentBox = ParentBox { center: (0.0, 0.0), size: (0.0, 0.0), rotation: 0.0 };
}
