use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioGroupEntry {
    /// Uid of an `AudioClipAsset`.
    pub clip: i16,
    #[serde(default = "AudioGroupEntry::default_weight")]
    pub weight: f32,
}
impl AudioGroupEntry {
    pub fn new(clip: i16, weight: f32) -> AudioGroupEntry {
        AudioGroupEntry { clip, weight }
    }
    fn default_weight() -> f32 {
        1.0
    }
}
