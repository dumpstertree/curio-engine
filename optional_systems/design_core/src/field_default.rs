use crate::{Colour, Curve, Setting, Value};

/// What a field is when the file leaves it out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FieldDefault {
    Number(f32),
    Toggle(bool),
    Text(&'static str),
    /// Value, vary and curve.
    Value(f32, f32, &'static [[f32; 2]]),
    Colour(&'static str),
    NoColour,
    NoNumber,
    Pair(&'static str, &'static str),
    Pairs(&'static [[&'static str; 2]]),
    Colours(&'static [&'static str]),
    Numbers(&'static [f32]),
    Curve(&'static [[f32; 2]]),
    NoWeights,
    NoSpans,
}

impl FieldDefault {
    pub fn setting(self) -> Setting {
        let colour = |x: &str| Colour::parse(x).unwrap_or(Colour::new(1.0, 0.0, 1.0));
        match self {
            FieldDefault::Number(x) => Setting::Number(x),
            FieldDefault::Toggle(x) => Setting::Toggle(x),
            FieldDefault::Text(x) => Setting::Text(x.to_string()),
            FieldDefault::Value(value, vary, curve) => Setting::Value(Value::new(value, vary, Curve::new(curve))),
            FieldDefault::Colour(x) => Setting::Colour(Some(colour(x))),
            FieldDefault::NoColour => Setting::Colour(None),
            FieldDefault::NoNumber => Setting::Maybe(None),
            FieldDefault::Pair(a, b) => Setting::Pair([colour(a), colour(b)]),
            FieldDefault::Pairs(list) => Setting::Pairs(list.iter().map(|[a, b]| [colour(a), colour(b)]).collect()),
            FieldDefault::Colours(list) => Setting::Colours(list.iter().map(|x| colour(x)).collect()),
            FieldDefault::Numbers(list) => Setting::Numbers(list.to_vec()),
            FieldDefault::NoWeights => Setting::Weights(vec![]),
            FieldDefault::NoSpans => Setting::Spans(vec![]),
            FieldDefault::Curve(points) => Setting::Curve(Curve::new(points)),
        }
    }
}
