/// How a field may be set, which decides how it is read, checked and shown in the inspector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    Number,
    Whole,
    Toggle,
    Text,
    /// One of the names.
    Choice(&'static [&'static str]),
    /// The path of a picture of the artist's.
    Picture,
    /// The name of a map.
    Map,
    /// The name of a shape, of a spot on a wall, or of what a placement put there.
    Spot,
    /// Two numbers: along and across.
    Two,
    /// Maps, each with the range it must be in.
    Needs,
    /// Maps, each with the value liked best and how much it matters.
    Likes,
    /// Names of shapes, each with a distance.
    Clear,
    Colour,
    Colours,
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
            FieldKind::Choice(_) => "choice",
            FieldKind::Picture => "a picture's path",
            FieldKind::Map => "a map's name",
            FieldKind::Spot => "a shape's name",
            FieldKind::Two => "two numbers",
            FieldKind::Needs => "maps and ranges",
            FieldKind::Likes => "maps, `at` and `weight`",
            FieldKind::Clear => "shapes and distances",
            FieldKind::Colour => "colour",
            FieldKind::Colours => "colours",
            FieldKind::Seeds => "whole numbers",
            FieldKind::Curve => "curve",
        }
    }
}
