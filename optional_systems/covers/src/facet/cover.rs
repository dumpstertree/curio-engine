use crate::{CoverAsset, CoverModel};
use covers_core::{Colour, CoverAt, CoverOptions, Ground};
use curio_core::{Assets, Color, FieldState, Matrix4x4};
use ext_rendering::DrawCall;
use facet::facet;
use gameplay::traits::field_override::FieldOverride;
use placement::SpaceAsset;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

// the side of the patch it grows on when nothing says otherwise, in metres
const PATCH: f32 = 10.0;

/// Draws ground covered by a `.cover` design: what is near the camera in full, and the rest as the ground's own colour.
#[facet]
pub struct Cover {
    pub cover: Option<Arc<CoverAsset>>,
    /// The ground it grows on; a flat patch without one.
    pub space: Option<Arc<SpaceAsset>>,
    /// The patch's size, about the form, in metres.
    pub width: f32,
    pub depth: f32,
    /// Which one; 0 picks one from where it first stands in the world, and keeps it when it moves.
    pub seed: u64,
    /// Seeds count through the ones the designer approved.
    pub approved_only: bool,
    /// How many lines high the game draws, so nothing is made thinner than a pixel; 0 takes 1080.
    pub lines: u32,
    /// Pixels to a metre of the stain laid over the ground; 0 leaves the ground to the game.
    pub stain: f32,
    /// The ground's own colour, for the stain to blend with. See-through is not known.
    pub ground: Color,
    /// A colour it leans to, as far as its alpha says.
    pub tint: Color,
    /// Its shadows are small and there are many, so it is off unless asked for.
    pub cast_shadows: bool,
    own_ground: Option<(Ground, u64)>,
    model: Option<CoverModel>,
    built_for: u64,
    seed_from_place: Option<u64>,
}

impl Cover {
    pub fn default() -> Cover {
        Cover {
            cover: None,
            space: None,
            width: PATCH,
            depth: PATCH,
            seed: 0,
            approved_only: false,
            lines: 0,
            stain: 4.0,
            ground: Color::default(),
            tint: Color::default(),
            cast_shadows: false,
            own_ground: None,
            model: None,
            built_for: 0,
            seed_from_place: None,
            owner: None,
        }
    }

    pub fn new(cover: Arc<CoverAsset>) -> Cover {
        Cover { cover: Some(cover), ..Cover::default() }
    }

    /// Grows it on ground the game describes, with what placement left on it, instead of `space`.
    pub fn set_ground(&mut self, ground: Ground) {
        let changes = self.own_ground.as_ref().map_or(0, |x| x.1) + 1;
        self.own_ground = Some((ground, changes));
    }

    /// The seed it is grown from at `world`: its own, or one from its place.
    pub fn seed_at(&self, world: &Matrix4x4) -> u64 {
        let seed = if self.seed != 0 {
            self.seed
        } else {
            self.seed_from_place
                .unwrap_or_else(|| Self::place_seed(world))
        };
        match (&self.cover, self.approved_only) {
            (Some(cover), true) => cover.file.approved_seed(seed),
            _ => seed,
        }
    }

    // FNV-1a over the place in centimetres, so every machine and build picks the same one
    fn place_seed(world: &Matrix4x4) -> u64 {
        let place = [0, 1, 2].map(|i| (world.model[3][i] * 100.0).round() as i64);
        let bytes = place.iter().flat_map(|x| x.to_le_bytes());
        bytes.fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1
    }

    /// What it grows on.
    pub fn grows_on(&self) -> Ground {
        match (&self.own_ground, &self.space) {
            (Some((ground, _)), _) => ground.clone(),
            (None, Some(space)) => Ground::new(space.space.clone()),
            (None, None) => {
                // a facet in a composition starts with every number at 0
                let [width, depth] = [self.width, self.depth].map(|x| if x > 0.0 { x } else { PATCH });
                Ground::patch(width, depth)
            }
        }
    }

    fn colour(x: Color) -> Option<(Colour, f32)> {
        (x.as_a_01() > 0.0).then(|| (Colour::new(x.as_r_01(), x.as_g_01(), x.as_b_01()), x.as_a_01()))
    }

    /// The grown cover at `world`, grown again when the design, its ground or a field it is grown by changed.
    pub fn model(&mut self, world: &Matrix4x4) -> Option<&mut CoverModel> {
        let cover = self.cover.clone()?;
        // a new form is at the origin until the first transform walk, so that place is not kept
        if self.seed_from_place.is_none() && world.model[3][..3] != [0.0; 3] {
            self.seed_from_place = Some(Self::place_seed(world));
        }
        let options = CoverOptions {
            seed: self.seed_at(world),
            lines: if self.lines == 0 { 1080 } else { self.lines },
            tint: Self::colour(self.tint),
            ..Default::default()
        };
        let mut hasher = DefaultHasher::new();
        (cover.instance_id, options.seed, options.lines, self.stain.to_bits()).hash(&mut hasher);
        (self.width.to_bits(), self.depth.to_bits(), self.space.as_ref().map(|x| x.instance_id)).hash(&mut hasher);
        self.own_ground.as_ref().map(|x| x.1).hash(&mut hasher);
        self.tint.hash(&mut hasher);
        self.ground.hash(&mut hasher);
        let key = hasher.finish();
        if self.model.is_none() || self.built_for != key {
            let grown = cover.grow(&self.grows_on(), &options);
            self.model = Some(CoverModel::new(Arc::new(grown), self.stain, Self::colour(self.ground).map(|x| x.0)));
            self.built_for = key;
        }
        self.model.as_mut()
    }

    /// What grows at `x` and `z` of the cover's own space; nothing before it was first drawn.
    pub fn at(&self, x: f32, z: f32) -> CoverAt {
        self.model
            .as_ref()
            .map(|m| m.cover.at(x, z))
            .unwrap_or_default()
    }

    /// What it looks like at `world`, seen from `eye` in the world.
    pub fn draw_calls(&mut self, world: &Matrix4x4, eye: [f32; 3]) -> Vec<DrawCall> {
        let shadows = self.cast_shadows;
        let eye = into(world, eye);
        let Some(model) = self.model(world) else { return vec![] };
        model.draw_calls(world, eye, Color::white(), shadows)
    }
}

// `p` in the space of `world`; far from everything where that has no size
fn into(world: &Matrix4x4, p: [f32; 3]) -> [f32; 3] {
    let m = &world.model;
    let d = [0, 1, 2].map(|i| p[i] - m[3][i]);
    let cross = |a: &[f32; 4], b: &[f32; 4]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let size = dot([m[0][0], m[0][1], m[0][2]], cross(&m[1], &m[2]));
    [dot(d, cross(&m[1], &m[2])) / size, dot(d, cross(&m[2], &m[0])) / size, dot(d, cross(&m[0], &m[1])) / size]
}

impl FieldOverride for Cover {
    fn apply(&mut self, field: &str, value: &str) {
        let value = value.trim();
        match field {
            // an unknown name is ignored rather than panicking on the lookup
            "cover" => {
                if let Some(uid) = Assets::try_lookup_key_for_name(value) {
                    self.cover = Some(Assets::load_asset::<CoverAsset>(&uid));
                }
            }
            "space" => {
                if let Some(uid) = Assets::try_lookup_key_for_name(value) {
                    self.space = Some(Assets::load_asset::<SpaceAsset>(&uid));
                }
            }
            "width" => self.width = value.parse().unwrap_or(self.width),
            "depth" => self.depth = value.parse().unwrap_or(self.depth),
            "seed" => self.seed = value.parse().unwrap_or(self.seed),
            "approved_only" => self.approved_only = value.parse().unwrap_or(self.approved_only),
            "lines" => self.lines = value.parse().unwrap_or(self.lines),
            "stain" => self.stain = value.parse().unwrap_or(self.stain),
            "ground" => self.ground = value.parse().unwrap_or(self.ground),
            "tint" => self.tint = value.parse().unwrap_or(self.tint),
            "cast_shadows" => self.cast_shadows = value.parse().unwrap_or(self.cast_shadows),
            _ => {}
        }
    }

    fn get_state(&self) -> Vec<FieldState> {
        // the assets are left out, as RendererStatic leaves its own: there is no name on them to give back
        vec![
            FieldState::new("width", self.width),
            FieldState::new("depth", self.depth),
            FieldState::new("seed", self.seed),
            FieldState::new("approved_only", self.approved_only),
            FieldState::new("lines", self.lines),
            FieldState::new("stain", self.stain),
            FieldState::new("ground", self.ground),
            FieldState::new("tint", self.tint),
            FieldState::new("cast_shadows", self.cast_shadows),
        ]
    }
}
