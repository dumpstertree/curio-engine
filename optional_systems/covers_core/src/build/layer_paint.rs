/// How many columns a layer's colours run through, from its first pair to its last.
pub const HUES: usize = 25;
/// How many shades each is kept in.
pub const SHADES: usize = 5;
/// The columns and shades a card has: each is a whole picture.
pub const CARD_HUES: usize = 5;
pub const CARD_SHADES: usize = 3;

/// Where a layer's colours are in the cover's picture, and what they come to.
#[derive(Debug, Clone, Default)]
pub struct LayerPaint {
    /// Uvs of the root and of the tip, by the ground's colour, then by shade and then by column.
    pub bands: Vec<[[f32; 2]; 2]>,
    /// Left, top, right and bottom of each picture: a card's by the ground's colour and shade, and then column, or a layer of models' by model and
    /// then by its material.
    pub cells: Vec<Vec<[f32; 4]>>,
    /// How many of the ground's colours it is kept in.
    pub grounds: usize,
    /// Its colour as a whole for each column, in linear light: what is left of it far off.
    pub mean: Vec<[f32; 3]>,
}
