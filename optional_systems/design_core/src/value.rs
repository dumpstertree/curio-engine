use crate::Curve;

/// A number that varies at random by `vary`, and may follow a curve: over its parent or along its own length, by the
/// field's kind. `vary` is a share of the value, or degrees for an angle.
#[derive(Debug, Clone, PartialEq)]
pub struct Value {
    pub value: f32,
    pub vary: f32,
    pub along: Curve,
    /// The pattern over the ground it follows, in a format that has them. Empty for none.
    pub by: String,
}

impl Value {
    pub fn new(value: f32, vary: f32, along: Curve) -> Value {
        Value { value, vary, along, by: String::new() }
    }

    pub fn plain(value: f32) -> Value {
        Value::new(value, 0.0, Curve::flat())
    }

    /// `value` changed by `random`, from -1 to 1. Angles vary by degrees, everything else by a share of itself.
    pub fn varied(&self, random: f32, angle: bool) -> f32 {
        if angle { self.value + random * self.vary } else { self.value * (1.0 + random * self.vary) }
    }

    /// `varied` times the curve at `t`.
    pub fn at(&self, random: f32, angle: bool, t: f32) -> f32 {
        self.varied(random, angle) * self.along.at(t)
    }
}
