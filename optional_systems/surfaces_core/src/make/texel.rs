use crate::Colour;

/// One spot of a surface as it is made.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Texel {
    pub colour: Colour,
    /// What is under the pieces there.
    pub base: Colour,
    /// How plainly anything of the layers shows, from 0 to 1.
    pub shown: f32,
    /// Metres over the pieces' faces. Nothing draws it yet.
    pub height: f32,
    pub gone: bool,
    /// How broken the piece is, 1 where it is gone.
    pub broken: f32,
}
