use crate::{PlantAsset, PlantModel};
use curio_core::{Assets, Color, FieldState, Matrix4x4};
use ext_rendering::DrawCall;
use facet::facet;
use gameplay::traits::field_override::FieldOverride;
use plants_core::{Colour, GrowOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// Draws one plant grown from a `.plant` design, at the detail level its distance from the camera calls for,
/// fading from one to the next.
#[facet]
pub struct Plant {
    pub plant: Option<Arc<PlantAsset>>,
    /// Which plant; 0 picks one from where it first stands in the world, and keeps it when it moves.
    pub seed: u64,
    /// Seeds count through the ones the designer approved.
    pub approved_only: bool,
    /// One of the plant's named states, or empty.
    pub state: String,
    /// In place of the plant's own; none keeps it.
    pub scale: Option<f32>,
    pub age: Option<f32>,
    pub leafiness: Option<f32>,
    pub season: Option<f32>,
    /// A colour the leaves lean to, as far as its alpha says.
    pub tint: Color,
    /// Off leaves it out of the sun and point light shadow maps.
    pub cast_shadows: bool,
    model: Option<Arc<PlantModel>>,
    grown_for: u64,
    seed_from_place: Option<u64>,
}

impl Plant {
    pub fn default() -> Plant {
        Plant {
            plant: None,
            seed: 0,
            approved_only: false,
            state: String::new(),
            scale: None,
            age: None,
            leafiness: None,
            season: None,
            tint: Color::default(),
            cast_shadows: true,
            model: None,
            grown_for: 0,
            seed_from_place: None,
            owner: None,
        }
    }

    pub fn new(plant: Arc<PlantAsset>) -> Plant {
        Plant { plant: Some(plant), ..Plant::default() }
    }

    /// The seed it grows from at `world`: its own, or one from its place.
    pub fn seed_at(&self, world: &Matrix4x4) -> u64 {
        let seed = if self.seed != 0 {
            self.seed
        } else {
            self.seed_from_place
                .unwrap_or_else(|| Self::place_seed(world))
        };
        match (&self.plant, self.approved_only) {
            (Some(plant), true) => plant.approved_seed(seed),
            _ => seed,
        }
    }

    // FNV-1a over the place in centimetres, so every machine and build picks the same plant
    fn place_seed(world: &Matrix4x4) -> u64 {
        let place = [0, 1, 2].map(|i| (world.model[3][i] * 100.0).round() as i64);
        let bytes = place.iter().flat_map(|x| x.to_le_bytes());
        bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1
    }

    /// What it asks `plants_core` to grow at `world`.
    pub fn options(&self, world: &Matrix4x4) -> GrowOptions {
        let tint = (self.tint.as_a_01() > 0.0).then(|| (Colour::new(self.tint.as_r_01(), self.tint.as_g_01(), self.tint.as_b_01()), self.tint.as_a_01()));
        GrowOptions {
            seed: self.seed_at(world),
            state: (!self.state.is_empty()).then(|| self.state.clone()),
            scale: self.scale,
            age: self.age,
            leafiness: self.leafiness,
            season: self.season,
            tint,
            ..Default::default()
        }
    }

    /// The grown plant at `world`, grown again when the design or a field it grows by changed.
    pub fn model(&mut self, world: &Matrix4x4) -> Option<Arc<PlantModel>> {
        let plant = self.plant.clone()?;
        // a new form is at the origin until the first transform walk, so that place is not kept
        if self.seed_from_place.is_none() && world.model[3][..3] != [0.0; 3] {
            self.seed_from_place = Some(Self::place_seed(world));
        }
        let options = self.options(world);
        let mut hasher = DefaultHasher::new();
        (plant.instance_id, options.seed, &options.state).hash(&mut hasher);
        [options.scale, options.age, options.leafiness, options.season]
            .map(|x| x.map(f32::to_bits))
            .hash(&mut hasher);
        self.tint.hash(&mut hasher);
        let key = hasher.finish();
        if self.model.is_none() || self.grown_for != key {
            self.model = Some(Arc::new(PlantModel::new(plant.grow(&options))));
            self.grown_for = key;
        }
        self.model.clone()
    }

    /// What it looks like at `world`, `distance` metres from the camera.
    pub fn draw_calls(&mut self, world: &Matrix4x4, distance: f32) -> Vec<DrawCall> {
        let Some(model) = self.model(world) else { return vec![] };
        model.draw_calls_from(world, distance, Color::white(), self.cast_shadows)
    }
}

impl FieldOverride for Plant {
    fn apply(&mut self, field: &str, value: &str) {
        let value = value.trim();
        // empty or `none` keeps the plant's own
        let own = |x: Option<f32>| if value.is_empty() || value == "none" { None } else { value.parse().ok().or(x) };
        match field {
            "plant" => {
                // an unknown name is ignored rather than panicking on the lookup
                if let Some(uid) = Assets::try_lookup_key_for_name(value) {
                    self.plant = Some(Assets::load_asset::<PlantAsset>(&uid));
                }
            }
            "seed" => self.seed = value.parse().unwrap_or(self.seed),
            "approved_only" => self.approved_only = value.parse().unwrap_or(self.approved_only),
            "state" => self.state = value.trim_matches('"').to_string(),
            "scale" => self.scale = own(self.scale),
            "age" => self.age = own(self.age),
            "leafiness" => self.leafiness = own(self.leafiness),
            "season" => self.season = own(self.season),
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
            FieldState::new("state", self.state.clone()),
            FieldState::new("scale", self.scale),
            FieldState::new("age", self.age),
            FieldState::new("leafiness", self.leafiness),
            FieldState::new("season", self.season),
            FieldState::new("tint", self.tint),
            FieldState::new("cast_shadows", self.cast_shadows),
        ]
    }
}
