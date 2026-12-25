use covers_core::{Cover, CoverFile, CoverOptions, Fix, Ground};
use curio_core::{AssetCommon, Assets, Random};
use design_assets::{ModelMeshAsset, PictureAsset};
use placement::PlacementAsset;
use std::sync::Arc;

/// A `.cover` file: a design that grows over any ground, differently for each seed.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverAsset {
    pub instance_id: i32,
    pub file: CoverFile,
    /// What was wrong with the file and put right when it was read.
    pub fixes: Vec<Fix>,
}

impl CoverAsset {
    pub fn new(file: CoverFile) -> CoverAsset {
        CoverAsset {
            instance_id: Random::range_int(-99_999_999, 99_999_999),
            file,
            fixes: vec![],
        }
    }

    /// The cover over `ground`, as plain meshes, stain and measurements. Pictures and models the file names are loaded
    /// from the project's assets, and so is its `placement` when `ground` has none.
    pub fn grow(&self, ground: &Ground, options: &CoverOptions) -> Cover {
        let mut options = options.clone();
        for name in self.file.picture_names() {
            if options.pictures.iter().all(|x| x.0 != name)
                && let Some(uid) = Assets::try_lookup_key_for_name(&name)
            {
                let picture = Assets::load_asset::<PictureAsset>(&uid).picture.clone();
                options.pictures.push((name, picture));
            }
        }
        for name in self.file.model_names() {
            if options.models.iter().all(|x| x.0 != name)
                && let Some(uid) = Assets::try_lookup_key_for_name(&name)
            {
                let model = Assets::load_asset::<ModelMeshAsset>(&uid).model.clone();
                options.models.push((name, model));
            }
        }
        let mut ground = ground.clone();
        let placement = self.file.text("placement");
        let mut missing = false;
        if ground.placement.is_none() && !placement.is_empty() {
            match Assets::try_lookup_key_for_name(&placement) {
                Some(uid) => ground.placement = Some(Arc::new(Assets::load_asset::<PlacementAsset>(&uid).file.clone())),
                None => missing = true,
            }
        }
        let mut cover = Cover::new(&self.file, &ground, &options);
        if missing {
            cover
                .fixes
                .push(Fix::new("placement", format!("there is no `{placement}`; its maps are left out")));
        }
        cover
    }
}

impl AssetCommon<CoverAsset> for CoverAsset {
    fn from_bits(bits: &Vec<u8>) -> CoverAsset {
        let (file, fixes) = CoverFile::read(&String::from_utf8_lossy(bits));
        CoverAsset { fixes, ..CoverAsset::new(file) }
    }
}
