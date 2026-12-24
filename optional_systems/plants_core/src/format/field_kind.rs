/// How a field may be set, which decides how it is read, checked and shown in the inspector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    Number,
    Whole,
    Toggle,
    Choice(&'static [&'static str]),
    /// One of the names, or the path of a picture of the artist's.
    ChoiceOrPicture(&'static [&'static str]),
    Text,
    /// The path of a `.glb`.
    Model,
    /// `{ value, vary }`: R in the ticket's tables.
    Ranged,
    /// R plus a curve over where on the parent it grows: P.
    Placed,
    /// R plus a curve along its own length: S.
    Along,
    Colour,
    OptionalColour,
    OptionalNumber,
    Pair,
    Pairs,
    Vector(usize),
    Seeds,
    Curve,
}

impl FieldKind {
    /// What the ticket's tables call it.
    pub fn letter(self) -> &'static str {
        match self {
            FieldKind::Ranged => "R",
            FieldKind::Placed => "P",
            FieldKind::Along => "S",
            _ => "N",
        }
    }

    pub fn is_value(self) -> bool {
        matches!(self, FieldKind::Ranged | FieldKind::Placed | FieldKind::Along)
    }
}
