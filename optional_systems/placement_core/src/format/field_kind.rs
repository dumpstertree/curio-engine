use crate::NameKind;

/// How a field may be set, which decides how it is read, checked and shown in the inspector.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldKind {
    Number,
    Whole,
    Toggle,
    Choice(&'static [&'static str]),
    Text,
    Name(NameKind),
    Names(NameKind),
    /// `[low, high]`.
    Span,
    WholeSpan,
    /// Two values in either order.
    Ends,
    /// A number for each name.
    Amounts(NameKind),
    /// `[low, high]` for each map.
    Needs,
    /// The value it prefers of each map, and how much it cares.
    Likes,
    Curve,
    Turn,
    At,
    Around,
    Data,
    Colour,
    /// The path of a `.glb`.
    Model,
}
