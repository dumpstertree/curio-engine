/// How much of one layer grows at a place.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerAt {
    /// The layer's id.
    pub id: String,
    /// How many to a square metre.
    pub density: f32,
    /// How tall a strand usually is here, or how large anything else.
    pub size: f32,
    /// Share of the ground it hides, seen from standing height a little way off.
    pub hides: f32,
}
