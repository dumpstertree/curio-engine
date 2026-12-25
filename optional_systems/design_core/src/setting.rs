use crate::{Colour, Curve, Value};

/// The value of one field as the file has it.
#[derive(Debug, Clone, PartialEq)]
pub enum Setting {
    Number(f32),
    Toggle(bool),
    Text(String),
    Value(Value),
    /// None where the field can be left without one.
    Colour(Option<Colour>),
    Pair([Colour; 2]),
    Pairs(Vec<[Colour; 2]>),
    Colours(Vec<Colour>),
    Numbers(Vec<f32>),
    Curve(Curve),
    /// None where a number can be left out.
    Maybe(Option<f32>),
    /// Names, each with how often it is picked.
    Weights(Vec<(String, f32)>),
    /// Names, each with two numbers: a range, or what is liked and how much.
    Spans(Vec<(String, [f32; 2])>),
}

impl Setting {
    pub fn number(&self) -> f32 {
        match self {
            Setting::Number(x) => *x,
            Setting::Value(x) => x.value,
            Setting::Toggle(x) => *x as u8 as f32,
            Setting::Maybe(x) => x.unwrap_or(0.0),
            _ => 0.0,
        }
    }

    pub fn value(&self) -> Value {
        match self {
            Setting::Value(x) => x.clone(),
            other => Value::plain(other.number()),
        }
    }

    pub fn toggle(&self) -> bool {
        match self {
            Setting::Toggle(x) => *x,
            other => other.number() != 0.0,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Setting::Text(x) => x,
            _ => "",
        }
    }
}
