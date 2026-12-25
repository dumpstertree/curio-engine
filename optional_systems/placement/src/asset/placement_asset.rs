use curio_core::{AssetCommon, Random};
use placement_core::{Fix, PlaceOptions, Placed, PlacementFile, Space};

/// A `.placement` file: rules that fill any space, differently for each seed.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacementAsset {
    pub instance_id: i32,
    pub file: PlacementFile,
    /// What was wrong with the file and put right when it was read.
    pub fixes: Vec<Fix>,
}

impl PlacementAsset {
    pub fn new(file: PlacementFile) -> PlacementAsset {
        PlacementAsset {
            instance_id: Random::range_int(-99_999_999, 99_999_999),
            file,
            fixes: vec![],
        }
    }

    /// What goes where in `space`: the same for the same file, space and seed, on every machine.
    pub fn place(&self, space: &Space, seed: u64) -> Placed {
        self.file.place(space, seed)
    }

    /// `place` with a report, or over the result of another file.
    pub fn place_with(&self, space: &Space, seed: u64, options: &PlaceOptions) -> Placed {
        self.file.place_with(space, seed, options)
    }
}

impl AssetCommon<PlacementAsset> for PlacementAsset {
    fn from_bits(bits: &Vec<u8>) -> PlacementAsset {
        let (file, fixes) = PlacementFile::read(&String::from_utf8_lossy(bits));
        PlacementAsset { fixes, ..PlacementAsset::new(file) }
    }
}
