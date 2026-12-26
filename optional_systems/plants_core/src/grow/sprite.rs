use crate::grow::maths::V3;
use crate::{Colour, Hold, SpriteForm};

/// A leaf, leaf cluster or bloom: a small shape set on a stem.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprite {
    pub layer: usize,
    pub form: SpriteForm,
    /// Its base, where it meets its stalk or stem.
    pub origin: V3,
    /// Unit vectors: from base to tip, across it, and out of its face.
    pub along: V3,
    pub across: V3,
    pub normal: V3,
    /// Metres from base to tip, and across.
    pub length: f32,
    pub width: f32,
    /// Base and tip colours, before shading.
    pub colours: [Colour; 2],
    /// How light it is drawn, 1 as it is.
    pub shade: f32,
    /// Away from the middle of the crown, for what is lit as part of one with a single normal.
    pub outward: V3,
    pub two_sided: bool,
    /// Decides which levels keep it, apart from its shape.
    pub key: u64,
    pub depth: usize,
    pub hold: Hold,
}
