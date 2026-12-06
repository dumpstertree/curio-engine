use curio_core::AssetCommon;
use std::sync::Arc;

/// An encoded audio file (wav, ogg, flac or mp3). The audio system component decodes it the first time it plays.
#[derive(Clone)]
pub struct AudioClipAsset {
    pub bytes: Arc<[u8]>,
}
impl AssetCommon<AudioClipAsset> for AudioClipAsset {
    fn from_bits(bits: &Vec<u8>) -> AudioClipAsset {
        AudioClipAsset { bytes: Arc::from(bits.as_slice()) }
    }
}
