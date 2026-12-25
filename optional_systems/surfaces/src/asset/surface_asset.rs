use curio_core::{AssetCommon, Assets, Random};
use design_assets::PictureAsset;
use placement::PlacementAsset;
use std::sync::Arc;
use surfaces_core::{Fix, Place, Surface, SurfaceFile, SurfaceOptions};

/// A `.surface` file: a design for floors and walls, that comes out differently in every place.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceAsset {
    pub instance_id: i32,
    pub file: SurfaceFile,
    /// What was wrong with the file and put right when it was read.
    pub fixes: Vec<Fix>,
}

impl SurfaceAsset {
    pub fn new(file: SurfaceFile) -> SurfaceAsset {
        SurfaceAsset {
            instance_id: Random::range_int(-99_999_999, 99_999_999),
            file,
            fixes: vec![],
        }
    }

    /// The surface laid over `place`, to make as plain pictures and meshes and to ask what is where. Pictures the file names
    /// are loaded from the project's assets, and so is its `placement` when `place` has none.
    pub fn lay(&self, place: &Place, options: &SurfaceOptions) -> Surface {
        let mut options = options.clone();
        for name in self.file.picture_names() {
            if options.pictures.iter().all(|x| x.0 != name)
                && let Some(uid) = Assets::try_lookup_key_for_name(&name)
            {
                let picture = Assets::load_asset::<PictureAsset>(&uid).picture.clone();
                options.pictures.push((name, picture));
            }
        }
        let mut place = place.clone();
        let placement = self.file.text("placement");
        let mut missing = false;
        if place.placement.is_none() && !placement.is_empty() {
            match Assets::try_lookup_key_for_name(&placement) {
                Some(uid) => place.placement = Some(Arc::new(Assets::load_asset::<PlacementAsset>(&uid).file.clone())),
                None => missing = true,
            }
        }
        let mut surface = Surface::new(&self.file, &place, &options);
        if missing {
            surface
                .fixes
                .push(Fix::new("placement", format!("there is no `{placement}`; its maps are left out")));
        }
        surface
    }
}

impl AssetCommon<SurfaceAsset> for SurfaceAsset {
    fn from_bits(bits: &Vec<u8>) -> SurfaceAsset {
        let (file, fixes) = SurfaceFile::read(&String::from_utf8_lossy(bits));
        SurfaceAsset { fixes, ..SurfaceAsset::new(file) }
    }
}
