/// How much of one layer there is at a place.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerAt {
    /// The layer's id.
    pub id: String,
    /// From 0 to 1.
    pub amount: f32,
}
