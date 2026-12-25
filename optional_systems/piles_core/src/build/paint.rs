use crate::{Colour, PieceFile, PileFile, Setting};
use design_core::maths::V3;

/// How a piece, or a part of one, is coloured.
#[derive(Debug, Clone, PartialEq)]
pub struct Paint {
    pub pairs: Vec<[Colour; 2]>,
    pub edges: f32,
    pub cover: f32,
    pub cover_pair: [Colour; 2],
    pub cover_side: V3,
}

impl Paint {
    /// Each setting the part's, else the piece's, else the pile's own.
    pub fn new(pile: &PileFile, piece: Option<&PieceFile>, part: Option<&PieceFile>) -> Paint {
        let get = |name: &str| piece.map_or_else(|| pile.get(name), |x| pile.colour_setting(x, part, name));
        let grey = Colour::new(0.5, 0.5, 0.5);
        Paint {
            pairs: match get("colours") {
                Setting::Pairs(x) if !x.is_empty() => x,
                _ => vec![[grey; 2]],
            },
            edges: get("edges").number(),
            cover: get("cover").number(),
            cover_pair: match get("cover_colours") {
                Setting::Pair(x) => x,
                _ => [grey; 2],
            },
            cover_side: match get("cover_side").text() {
                "north" => [0.0, 0.0, -1.0],
                "south" => [0.0, 0.0, 1.0],
                "east" => [1.0, 0.0, 0.0],
                "west" => [-1.0, 0.0, 0.0],
                _ => [0.0, 1.0, 0.0],
            },
        }
    }
}
