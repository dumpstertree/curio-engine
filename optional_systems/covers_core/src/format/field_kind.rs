/// How a field may be set, which decides how it is read, checked and shown in the inspector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    Number,
    Whole,
    Toggle,
    Text,
    /// One of the names, or the path of a picture of the artist's.
    ChoiceOrPath(&'static [&'static str]),
    /// Paths of `.glb` files, each with how often it is picked.
    Models,
    /// `{ value, vary, by }`: varies at random, and follows a pattern.
    Varying,
    /// `{ value, by }`: follows a pattern.
    Following,
    /// The name of a pattern.
    Pattern,
    /// Maps or patterns, each with the range it must be in.
    Needs,
    /// Maps or patterns, each with the value liked best and how much it matters.
    Likes,
    /// Names of shapes, each with a distance.
    Clear,
    OptionalColour,
    Pair,
    Pairs,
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
            FieldKind::Text => "text",
            FieldKind::ChoiceOrPath(_) => "choice or path",
            FieldKind::Models => "paths and weights",
            FieldKind::Varying => "varies, follows",
            FieldKind::Following => "follows",
            FieldKind::Pattern => "a field's name",
            FieldKind::Needs => "maps and ranges",
            FieldKind::Likes => "maps, `at` and `weight`",
            FieldKind::Clear => "shapes and distances",
            FieldKind::OptionalColour => "colour or none",
            FieldKind::Pair => "colour pair",
            FieldKind::Pairs => "colour pairs",
            FieldKind::Seeds => "whole numbers",
            FieldKind::Curve => "curve",
        }
    }

    /// Whether it can follow a pattern with `by`.
    pub fn follows(self) -> bool {
        matches!(self, FieldKind::Varying | FieldKind::Following)
    }
}
