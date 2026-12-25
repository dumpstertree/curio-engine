use crate::{PileAsset, PileModel};
use curio_core::{Assets, Color, FieldState, Matrix4x4};
use ext_rendering::DrawCall;
use facet::facet;
use gameplay::traits::field_override::FieldOverride;
use piles_core::{Colour, PileOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// Draws one pile built from a `.pile` design, at the detail level its distance from the camera calls for.
#[facet]
pub struct Pile {
    pub pile: Option<Arc<PileAsset>>,
    /// Which pile; 0 picks one from where it first stands in the world, and keeps it when it moves.
    pub seed: u64,
    /// Seeds count through the ones the designer approved.
    pub approved_only: bool,
    /// In place of the pile's own; none keeps it.
    pub scale: Option<f32>,
    /// A colour it leans to, as far as its alpha says.
    pub tint: Color,
    /// Off leaves it out of the sun and point light shadow maps.
    pub cast_shadows: bool,
    model: Option<Arc<PileModel>>,
    built_for: u64,
    seed_from_place: Option<u64>,
}

impl Pile {
    pub fn default() -> Pile {
        Pile {
            pile: None,
            seed: 0,
            approved_only: false,
            scale: None,
            tint: Color::default(),
            cast_shadows: true,
            model: None,
            built_for: 0,
            seed_from_place: None,
            owner: None,
        }
    }

    pub fn new(pile: Arc<PileAsset>) -> Pile {
        Pile { pile: Some(pile), ..Pile::default() }
    }

    /// The seed it is built from at `world`: its own, or one from its place.
    pub fn seed_at(&self, world: &Matrix4x4) -> u64 {
        let seed = if self.seed != 0 {
            self.seed
        } else {
            self.seed_from_place
                .unwrap_or_else(|| Self::place_seed(world))
        };
        match (&self.pile, self.approved_only) {
            (Some(pile), true) => pile.approved_seed(seed),
            _ => seed,
        }
    }

    // FNV-1a over the place in centimetres, so every machine and build picks the same pile
    fn place_seed(world: &Matrix4x4) -> u64 {
        let place = [0, 1, 2].map(|i| (world.model[3][i] * 100.0).round() as i64);
        let bytes = place.iter().flat_map(|x| x.to_le_bytes());
        bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1
    }

    /// What it asks `piles_core` to build at `world`.
    pub fn options(&self, world: &Matrix4x4) -> PileOptions {
        let tint = (self.tint.as_a_01() > 0.0).then(|| (Colour::new(self.tint.as_r_01(), self.tint.as_g_01(), self.tint.as_b_01()), self.tint.as_a_01()));
        PileOptions {
            seed: self.seed_at(world),
            scale: self.scale,
            tint,
            ..Default::default()
        }
    }

    /// The built pile at `world`, built again when the design or a field it is built by changed.
    pub fn model(&mut self, world: &Matrix4x4) -> Option<Arc<PileModel>> {
        let pile = self.pile.clone()?;
        // a new form is at the origin until the first transform walk, so that place is not kept
        if self.seed_from_place.is_none() && world.model[3][..3] != [0.0; 3] {
            self.seed_from_place = Some(Self::place_seed(world));
        }
        let options = self.options(world);
        let mut hasher = DefaultHasher::new();
        (pile.instance_id, options.seed, options.scale.map(f32::to_bits)).hash(&mut hasher);
        self.tint.hash(&mut hasher);
        let key = hasher.finish();
        if self.model.is_none() || self.built_for != key {
            self.model = Some(Arc::new(PileModel::new(pile.build(&options))));
            self.built_for = key;
        }
        self.model.clone()
    }

    /// What it looks like at `world`, `distance` metres from the camera.
    pub fn draw_calls(&mut self, world: &Matrix4x4, distance: f32) -> Vec<DrawCall> {
        let Some(model) = self.model(world) else { return vec![] };
        model.draw_calls(world, model.level_at(distance), Color::white(), self.cast_shadows)
    }
}

impl FieldOverride for Pile {
    fn apply(&mut self, field: &str, value: &str) {
        let value = value.trim();
        // empty or `none` keeps the pile's own
        let own = |x: Option<f32>| if value.is_empty() || value == "none" { None } else { value.parse().ok().or(x) };
        match field {
            "pile" => {
                // an unknown name is ignored rather than panicking on the lookup
                if let Some(uid) = Assets::try_lookup_key_for_name(value) {
                    self.pile = Some(Assets::load_asset::<PileAsset>(&uid));
                }
            }
            "seed" => self.seed = value.parse().unwrap_or(self.seed),
            "approved_only" => self.approved_only = value.parse().unwrap_or(self.approved_only),
            "scale" => self.scale = own(self.scale),
            "tint" => self.tint = value.parse().unwrap_or(self.tint),
            "cast_shadows" => self.cast_shadows = value.parse().unwrap_or(self.cast_shadows),
            _ => {}
        }
    }

    fn get_state(&self) -> Vec<FieldState> {
        // the asset is left out, as RendererStatic leaves its own: there is no name on it to give back
        vec![
            FieldState::new("seed", self.seed),
            FieldState::new("approved_only", self.approved_only),
            FieldState::new("scale", self.scale),
            FieldState::new("tint", self.tint),
            FieldState::new("cast_shadows", self.cast_shadows),
        ]
    }
}
