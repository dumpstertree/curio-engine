use crate::{At, Curve, Field, FieldKind, Setting, Turn};

/// What a field is when the file leaves it out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldDefault {
    Number(f32),
    Text(&'static str),
    Span(f32, f32),
    /// None, off or empty, by the field's kind.
    None,
}

impl FieldDefault {
    pub fn setting(field: &Field) -> Setting {
        match (field.default, field.kind) {
            (FieldDefault::Number(x), _) => Setting::Number(x),
            (FieldDefault::Text(x), _) => Setting::Text(x.to_string()),
            (FieldDefault::Span(a, b), _) => Setting::Span([a, b]),
            (_, FieldKind::Number | FieldKind::Whole) => Setting::Number(0.0),
            (_, FieldKind::Toggle) => Setting::Toggle(false),
            (_, FieldKind::Choice(_) | FieldKind::Text | FieldKind::Name(_) | FieldKind::Model) => Setting::Text(String::new()),
            (_, FieldKind::Names(_)) => Setting::Names(vec![]),
            (_, FieldKind::Span | FieldKind::WholeSpan | FieldKind::Ends) => Setting::Span([0.0, 1.0]),
            (_, FieldKind::Amounts(_)) => Setting::Amounts(vec![]),
            (_, FieldKind::Needs) => Setting::Needs(vec![]),
            (_, FieldKind::Likes) => Setting::Likes(vec![]),
            (_, FieldKind::Curve) => Setting::Curve(Curve::default()),
            (_, FieldKind::Turn) => Setting::Turn(Turn::Any),
            (_, FieldKind::At) => Setting::At(At::Anywhere),
            (_, FieldKind::Around) => Setting::Around(vec![]),
            (_, FieldKind::Data) => Setting::Data(Default::default()),
            (_, FieldKind::Colour) => Setting::Colour(None),
        }
    }
}
