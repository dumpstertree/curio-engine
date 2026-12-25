use crate::LayerAt;

/// What grows at a place: for the sound of a footstep, whether someone can hide there, or how a wheel is slowed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoverAt {
    /// How high the tallest layer usually stands here; 0 where nothing grows.
    pub height: f32,
    /// How many elements to a square metre, of all layers.
    pub density: f32,
    /// Share of the ground that is hidden, from 0 to 1.
    pub thick: f32,
    /// The id of the layer that hides the most ground; none where nothing grows.
    pub kind: Option<String>,
    /// Those that grow here, in the file's order.
    pub layers: Vec<LayerAt>,
}
