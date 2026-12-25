use crate::PieceModelAsset;
use curio_core::{AssetCommon, Assets, Random};
use piles_core::{Built, Fix, PileFile, PileGroup, PileOptions, Setting};

/// A `.pile` file: a design that builds as many different piles as there are seeds.
#[derive(Debug, Clone, PartialEq)]
pub struct PileAsset {
    pub instance_id: i32,
    pub pile: PileFile,
    /// What was wrong with the file and put right when it was read.
    pub fixes: Vec<Fix>,
}

impl PileAsset {
    pub fn new(pile: PileFile) -> PileAsset {
        PileAsset {
            instance_id: Random::range_int(-99_999_999, 99_999_999),
            pile,
            fixes: vec![],
        }
    }

    /// The pile `options` picks, as plain meshes, picture and measurements. Models the file names are loaded from the
    /// project's assets.
    pub fn build(&self, options: &PileOptions) -> Built {
        piles_core::build(&self.pile, &self.with_models(options))
    }

    /// Adds the pile `options` picks to `group`, whose piles are drawn as one: at `position`, turned `degrees`. What
    /// comes back has its measurements and pieces.
    pub fn add_to(&self, group: &mut PileGroup, options: &PileOptions, position: [f32; 3], degrees: f32) -> Built {
        group.add(&self.pile, &self.with_models(options), position, degrees)
    }

    fn with_models(&self, options: &PileOptions) -> PileOptions {
        let mut options = options.clone();
        for name in self.pile.model_names() {
            if options.models.iter().all(|(x, _)| *x != name)
                && let Some(uid) = Assets::try_lookup_key_for_name(&name)
            {
                let model = Assets::load_asset::<PieceModelAsset>(&uid).model.clone();
                options.models.push((name, model));
            }
        }
        options
    }

    /// The `n`th of the seeds the designer approved, or `n` itself when there are none.
    pub fn approved_seed(&self, n: u64) -> u64 {
        match self.pile.get("seeds") {
            Setting::Numbers(list) if !list.is_empty() => list[(n % list.len() as u64) as usize] as u64,
            _ => n,
        }
    }
}

impl AssetCommon<PileAsset> for PileAsset {
    fn from_bits(bits: &Vec<u8>) -> PileAsset {
        let (pile, fixes) = PileFile::read(&String::from_utf8_lossy(bits));
        PileAsset { fixes, ..PileAsset::new(pile) }
    }
}
