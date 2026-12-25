/// What was in the way at a square: its name, how much there was of it and how much was wanted.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Obstruction {
    pub by: String,
    pub was: f32,
    pub wanted: f32,
}
