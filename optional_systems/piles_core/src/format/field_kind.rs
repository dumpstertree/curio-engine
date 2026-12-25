/// How a field may be set, which decides how it is read, checked and shown in the inspector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    Number,
    Whole,
    Toggle,
    Choice(&'static [&'static str]),
    /// One of the names, or a curve of the artist's.
    ChoiceOrCurve(&'static [&'static str]),
    Text,
    /// Paths of `.glb` files, each with how often it is picked.
    Models,
    /// `{ value, vary }`.
    Ranged,
    /// `Ranged` plus a curve from the pile's middle to its edge.
    Out,
    OptionalColour,
    Pair,
    Pairs,
    Vector(usize),
    Seeds,
    Curve,
}

impl FieldKind {
    /// How the docs name what it takes.
    pub fn title(self) -> &'static str {
        match self {
            FieldKind::Number => "number",
            FieldKind::Whole => "whole number",
            FieldKind::Toggle => "true or false",
            FieldKind::Choice(_) => "choice",
            FieldKind::ChoiceOrCurve(_) => "choice or curve",
            FieldKind::Text => "text",
            FieldKind::Models => "paths and weights",
            FieldKind::Ranged => "varies",
            FieldKind::Out => "varies, curve",
            FieldKind::OptionalColour => "colour or none",
            FieldKind::Pair => "colour pair",
            FieldKind::Pairs => "colour pairs",
            FieldKind::Vector(_) => "numbers",
            FieldKind::Seeds => "whole numbers",
            FieldKind::Curve => "curve",
        }
    }

    pub fn is_value(self) -> bool {
        matches!(self, FieldKind::Ranged | FieldKind::Out)
    }
}
