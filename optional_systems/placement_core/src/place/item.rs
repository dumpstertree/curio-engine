use crate::Data;
use std::sync::Arc;

/// One thing that goes somewhere.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub thing: String,
    /// The id of the rule that placed it.
    pub rule: String,
    /// Across the space, up, and along it.
    pub position: [f32; 3],
    /// Which way it faces, in degrees from 0 to 360: 0 is +z and 90 is +x.
    pub turn: f32,
    pub scale: f32,
    /// A number of its own, for anything else the game picks at random.
    pub seed: u64,
    /// How well the spot suited it, from 0 to 1; a gathered thing has the score of what it is gathered round.
    pub score: f32,
    /// What it was gathered round, by place in the same list.
    pub around: Option<usize>,
    /// The rule's `data`, untouched.
    pub data: Arc<Data>,
    /// The spacing it was placed with.
    pub spacing: f32,
}
