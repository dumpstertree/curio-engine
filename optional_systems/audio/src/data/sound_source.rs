use serde::{Deserialize, Serialize};

/// What a sound plays: one clip, or a group that picks a clip each time it plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoundSource {
    /// Uid of an `AudioClipAsset`.
    Clip(i16),
    /// Uid of an `AudioGroupAsset`.
    Group(i16),
}
