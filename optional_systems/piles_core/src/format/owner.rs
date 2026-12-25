use crate::ShapeType;

/// Whose field it is: the pile's own, a piece's, or a part's of a `parts` piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Pile,
    Piece(ShapeType),
    Part(ShapeType),
}

impl Owner {
    /// Every owner a field can have.
    pub fn all() -> Vec<Owner> {
        let mut out = vec![Owner::Pile];
        out.extend(ShapeType::ALL.map(Owner::Piece));
        out.extend(
            ShapeType::ALL
                .into_iter()
                .filter(|x| x.is_simple())
                .map(Owner::Part),
        );
        out
    }

    /// Its bit in `Field::applies`.
    pub fn bit(self) -> u16 {
        match self {
            Owner::Pile => 1 << 15,
            Owner::Piece(shape) => 1 << (shape as u16),
            Owner::Part(shape) => 1 << (shape as u16 + 8),
        }
    }

    /// As in `a stone piece`.
    pub fn title(self) -> String {
        match self {
            Owner::Pile => "a pile".to_string(),
            Owner::Piece(shape) => format!("a {} piece", shape.name()),
            Owner::Part(shape) => format!("a {} part", shape.name()),
        }
    }
}
