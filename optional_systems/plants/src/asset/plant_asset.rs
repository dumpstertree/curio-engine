use crate::PictureAsset;
use curio_core::{AssetCommon, Assets, Random};
use plants_core::{Field, FieldKind, Fix, GrowOptions, Grown, PlantFile, Setting, fields_of};

/// A `.plant` file: a design that grows as many different plants as there are seeds.
#[derive(Debug, Clone, PartialEq)]
pub struct PlantAsset {
    pub instance_id: i32,
    pub plant: PlantFile,
    /// What was wrong with the file and put right when it was read.
    pub fixes: Vec<Fix>,
}

impl PlantAsset {
    pub fn new(plant: PlantFile) -> PlantAsset {
        PlantAsset {
            instance_id: Random::range_int(-99_999_999, 99_999_999),
            plant,
            fixes: vec![],
        }
    }

    /// The plant `options` picks, as plain meshes, picture and measurements. Pictures the file names are loaded from
    /// the project's assets.
    pub fn grow(&self, options: &GrowOptions) -> Grown {
        let mut options = options.clone();
        for name in self.picture_names() {
            if options.pictures.iter().all(|(x, _)| *x != name) {
                if let Some(uid) = Assets::try_lookup_key_for_name(&name) {
                    let picture = Assets::load_asset::<PictureAsset>(&uid).picture.clone();
                    if picture.width > 0 {
                        options.pictures.push((name, picture));
                    }
                }
            }
        }
        plants_core::grow(&self.plant, &options)
    }

    /// The `n`th of the seeds the designer approved, or `n` itself when there are none.
    pub fn approved_seed(&self, n: u64) -> u64 {
        match self.plant.get("seeds") {
            Setting::Numbers(list) if !list.is_empty() => list[(n % list.len() as u64) as usize] as u64,
            _ => n,
        }
    }

    /// The names of pictures of the artist's that the file's fields give, as leaf outlines, cluster pictures or bark.
    pub fn picture_names(&self) -> Vec<String> {
        let named = |field: &Field, setting: &Setting| match (field.kind, setting) {
            (FieldKind::ChoiceOrPicture(names), Setting::Text(x)) if !names.contains(&x.as_str()) && !x.is_empty() => Some(x.clone()),
            _ => None,
        };
        let mut out = vec![];
        for field in fields_of(None) {
            if let Some(x) = named(field, &self.plant.get(field.name)) {
                out.push(x);
            }
        }
        for (layer, _) in self.plant.all_layers() {
            for (name, setting) in &layer.settings {
                if let Some(x) = layer.field(name).and_then(|f| named(f, setting)) {
                    out.push(x);
                }
            }
        }
        out
    }
}

impl AssetCommon<PlantAsset> for PlantAsset {
    fn from_bits(bits: &Vec<u8>) -> PlantAsset {
        let (plant, fixes) = PlantFile::read(&String::from_utf8_lossy(bits));
        PlantAsset { fixes, ..PlantAsset::new(plant) }
    }
}
