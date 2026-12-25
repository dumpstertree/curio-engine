/// What the preview takes for a map the game would supply. Never used in a game.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StandIn {
    Value(f32),
    /// Patches of this size.
    Noise(f32),
}
