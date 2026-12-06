use serde::{Deserialize, Serialize};

/// How an `AudioGroupAsset` picks its next clip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioPickMode {
    /// Weighted random, repeats allowed.
    #[default]
    Random,
    /// Weighted random, never the same clip twice in a row (unless the group has one clip).
    RandomNoRepeat,
    /// Every clip once in random order, then reshuffle. Weights are ignored.
    Shuffle,
}
