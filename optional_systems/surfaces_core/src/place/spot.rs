/// A named place on a wall or a column, for marks to be painted at and streaks to start from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Spot {
    pub name: String,
    /// Metres along it from its left end, and up it from its foot.
    pub at: [f32; 2],
    /// Degrees a mark there is turned, clockwise.
    pub turn: f32,
}

impl Spot {
    pub fn new(name: &str, along: f32, up: f32) -> Spot {
        Spot { name: name.to_string(), at: [along, up], turn: 0.0 }
    }
}
