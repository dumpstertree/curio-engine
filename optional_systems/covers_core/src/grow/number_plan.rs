use crate::grow::followed::Followed;
use crate::{PartFile, Value};

/// A layer's number that varies and may follow a pattern.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NumberPlan {
    pub value: f32,
    pub vary: f32,
    /// The pattern it follows, by its place in the file.
    pub by: Option<usize>,
}

impl NumberPlan {
    pub fn new(layer: &PartFile, name: &str, patterns: &[PartFile]) -> NumberPlan {
        let Value { value, vary, by, .. } = layer.value(name);
        NumberPlan {
            value,
            vary,
            by: patterns.iter().position(|x| x.id == by),
        }
    }

    /// Its value for one element, `random` from -1 to 1.
    pub fn at(&self, random: f32, patterns: &[Followed]) -> f32 {
        self.usual(patterns) * (1.0 + random * self.vary)
    }

    /// Its value before it varies.
    pub fn usual(&self, patterns: &[Followed]) -> f32 {
        self.value * self.by.map_or(1.0, |i| patterns[i].times)
    }
}
