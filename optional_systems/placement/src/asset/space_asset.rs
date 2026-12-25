use curio_core::{AssetCommon, Random};
use placement_core::{Fix, Space};

/// A `.space` file: a space saved by a game or drawn in the editor.
#[derive(Debug, Clone, PartialEq)]
pub struct SpaceAsset {
    pub instance_id: i32,
    pub space: Space,
    /// What was wrong with the file and put right when it was read.
    pub fixes: Vec<Fix>,
}

impl SpaceAsset {
    pub fn new(space: Space) -> SpaceAsset {
        SpaceAsset {
            instance_id: Random::range_int(-99_999_999, 99_999_999),
            space,
            fixes: vec![],
        }
    }
}

impl AssetCommon<SpaceAsset> for SpaceAsset {
    fn from_bits(bits: &Vec<u8>) -> SpaceAsset {
        let (space, fixes) = Space::read(&String::from_utf8_lossy(bits));
        SpaceAsset { fixes, ..SpaceAsset::new(space) }
    }
}
