use crate::Piece;

/// A gathered piece, ready to place.
#[derive(Debug, Clone, PartialEq)]
pub struct GatherPlan {
    pub things: Vec<(String, f32)>,
    pub count: [u32; 2],
    pub radius: [f32; 2],
    pub scale: [f32; 2],
    pub spacing: f32,
    pub clear: Vec<(String, f32)>,
    pub needs: Vec<(String, [f32; 2])>,
}

impl GatherPlan {
    pub fn new(piece: &Piece) -> GatherPlan {
        GatherPlan {
            things: piece.get("things").amounts(),
            count: piece.get("count").span().map(|x| x as u32),
            radius: piece.get("radius").span(),
            scale: piece.get("scale").span(),
            spacing: piece.get("spacing").number(),
            clear: piece.get("clear").amounts(),
            needs: piece.get("needs").needs(),
        }
    }
}
