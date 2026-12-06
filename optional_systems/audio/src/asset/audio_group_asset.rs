use crate::{AudioGroupEntry, AudioPickMode};
use curio_core::AssetCommon;
use serde::{Deserialize, Serialize};

/// A `.audiogroup` YAML file: clips to pick from, how to pick, and random volume and pitch ranges applied to each pick.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioGroupAsset {
    pub clips: Vec<AudioGroupEntry>,
    #[serde(default)]
    pub pick: AudioPickMode,
    /// `[min, max]` multiplier on the sound's volume, rolled per pick.
    #[serde(default = "AudioGroupAsset::unit_range")]
    pub volume: [f32; 2],
    /// `[min, max]` multiplier on the sound's pitch, rolled per pick.
    #[serde(default = "AudioGroupAsset::unit_range")]
    pub pitch: [f32; 2],
}
impl AudioGroupAsset {
    pub fn new(clips: Vec<AudioGroupEntry>, pick: AudioPickMode) -> AudioGroupAsset {
        AudioGroupAsset { clips, pick, volume: [1.0, 1.0], pitch: [1.0, 1.0] }
    }
    pub fn parse(text: &str) -> Result<AudioGroupAsset, String> {
        serde_yaml::from_str::<AudioGroupAsset>(text).map_err(|e| e.to_string())
    }
    fn unit_range() -> [f32; 2] {
        [1.0, 1.0]
    }
}
impl AssetCommon<AudioGroupAsset> for AudioGroupAsset {
    fn from_bits(bits: &Vec<u8>) -> AudioGroupAsset {
        let text = String::from_utf8_lossy(bits);
        AudioGroupAsset::parse(&text).unwrap_or_else(|e| panic!("Failed to parse AudioGroupAsset: {}", e))
    }
}
