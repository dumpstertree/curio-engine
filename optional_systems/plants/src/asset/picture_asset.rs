use curio_core::AssetCommon;
use plants_core::Picture;

/// A picture of the artist's that a plant names, as a leaf outline or bark, decoded to plain pixels for painting.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PictureAsset {
    pub picture: Picture,
}

impl AssetCommon<PictureAsset> for PictureAsset {
    fn from_bits(bits: &Vec<u8>) -> PictureAsset {
        // a picture that cannot be read is left out, so the plant falls back to a plain shape
        let Ok(image) = image::load_from_memory(bits) else { return PictureAsset::default() };
        let rgba = image.to_rgba8();
        PictureAsset {
            picture: Picture {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            },
        }
    }
}
