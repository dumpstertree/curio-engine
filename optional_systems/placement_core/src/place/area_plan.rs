use crate::Piece;

/// Needs and tags a square is held against: an area's, or a rule's own.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaPlan {
    pub id: String,
    pub needs: Vec<(String, [f32; 2])>,
    pub tags: Vec<String>,
    pub not_tags: Vec<String>,
}

impl AreaPlan {
    pub fn new(piece: &Piece) -> AreaPlan {
        AreaPlan {
            id: piece.id.clone(),
            needs: piece.get("needs").needs(),
            tags: piece.get("tags").names(),
            not_tags: piece.get("not_tags").names(),
        }
    }
}
