use crate::{Colour, LayerAt, PieceAt};

/// What a surface is like at a place: for what grows or falls on it to take its colour, or for the sound of a footstep.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceAt {
    /// As it is drawn.
    pub colour: Colour,
    /// What is under the pieces.
    pub base: Colour,
    /// Which piece lies there; none where there is no pattern, or the piece is gone.
    pub piece: Option<PieceAt>,
    /// How broken it is: 1 where the piece is gone.
    pub broken: f32,
    /// Metres over the pieces' faces: less in a joint, a crack or where a piece is gone. Nothing draws it yet.
    pub height: f32,
    /// Every layer that is on, from the bottom up.
    pub layers: Vec<LayerAt>,
}

impl SurfaceAt {
    /// Whether a piece or the joint round one is there.
    pub fn is_paved(&self) -> bool {
        self.piece.is_some()
    }

    /// How much there is of a layer; 0 when there is none of that id.
    pub fn amount(&self, layer: &str) -> f32 {
        self.layers
            .iter()
            .find(|x| x.id == layer)
            .map_or(0.0, |x| x.amount)
    }
}
