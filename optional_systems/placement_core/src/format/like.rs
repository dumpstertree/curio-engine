/// What a rule prefers of a map: the value it likes best, and how much it cares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Like {
    pub at: f32,
    pub weight: f32,
}

impl Like {
    /// What a spot's score is multiplied by where the map is `value`: 1 at `at`, less the further off.
    pub fn factor(&self, value: f32) -> f32 {
        (1.0 - self.weight * (value - self.at).abs()).max(0.0)
    }
}
