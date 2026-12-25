use crate::{SurfaceAsset, SurfaceModel};
use curio_core::{Assets, Color, FieldState, Matrix4x4};
use ext_rendering::DrawCall;
use facet::facet;
use gameplay::traits::field_override::FieldOverride;
use placement::SpaceAsset;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use surfaces_core::{Colour, Face, Floor, Place, SurfaceAt, SurfaceOptions};

// the side of the piece it makes when nothing says otherwise, in metres
const PATCH: f32 = 4.0;

/// Draws a flat piece of floor or wall, or a whole space's floor and walls, laid with a `.surface` design. Pieces beside
/// each other run on from one to the next.
#[facet]
pub struct Surface {
    pub surface: Option<Arc<SurfaceAsset>>,
    /// The ground it covers; a flat piece without one.
    pub space: Option<Arc<SpaceAsset>>,
    /// The piece's size about the form, in metres.
    pub width: f32,
    /// How far a floor goes along z, or how high a wall is.
    pub depth: f32,
    /// A wall that stands on the form and looks along its +z, instead of a floor.
    pub upright: bool,
    /// How high the walls round `space` are, in metres; 0 for none.
    pub walls: f32,
    /// Which one. All of one seed run on from each other, so 0 is no other than 1.
    pub seed: u64,
    /// Seeds count through the ones the designer approved.
    pub approved_only: bool,
    /// It is as old as `age`, not as the design says.
    pub aged: bool,
    /// From 0, newly laid, to 1, a ruin.
    pub age: f32,
    /// Texels to a metre; 0 takes 16.
    pub texels: f32,
    /// Only the layers, see-through where there are none, to lie over a mesh.
    pub over: bool,
    /// Metres it stands off what it lies on.
    pub lift: f32,
    /// A colour it leans to, as far as its alpha says.
    pub tint: Color,
    pub cast_shadows: bool,
    own_place: Option<(Place, u64)>,
    model: Option<SurfaceModel>,
    built_for: u64,
    /// Where it stood when it was first placed, which its pattern is laid out from.
    laid_at: Option<Matrix4x4>,
    /// From where the pattern has it to the form's own space.
    back: Matrix4x4,
}

impl Surface {
    pub fn default() -> Surface {
        Surface {
            surface: None,
            space: None,
            width: PATCH,
            depth: PATCH,
            upright: false,
            walls: 0.0,
            seed: 0,
            approved_only: false,
            aged: false,
            age: 0.0,
            texels: 0.0,
            over: false,
            lift: 0.0,
            tint: Color::default(),
            cast_shadows: false,
            own_place: None,
            model: None,
            built_for: 0,
            laid_at: None,
            back: Matrix4x4::default(),
            owner: None,
        }
    }

    pub fn new(surface: Arc<SurfaceAsset>) -> Surface {
        Surface { surface: Some(surface), ..Surface::default() }
    }

    /// Lays it over what the game describes, in the form's own space, instead of `space`.
    pub fn set_place(&mut self, place: Place) {
        let changes = self.own_place.as_ref().map_or(0, |x| x.1) + 1;
        self.own_place = Some((place, changes));
    }

    // what it covers when it is laid out from `world`, and from there back to the form's own space
    fn place(&self, world: &Matrix4x4) -> (Place, Matrix4x4) {
        let own = Matrix4x4::default();
        if let Some((place, _)) = &self.own_place {
            return (place.clone(), own);
        }
        if let Some(space) = &self.space {
            return (Place::of_space(space.space.clone(), self.walls), own);
        }
        // a facet in a composition starts with every number at 0
        let [width, depth] = [self.width, self.depth].map(|x| if x > 0.0 { x } else { PATCH });
        let m = &world.model;
        let at = [m[3][0], m[3][1], m[3][2]];
        // the way its x goes over the ground
        let l = m[0][0].hypot(m[0][2]);
        let along = if l > 1e-4 { [m[0][0] / l, m[0][2] / l] } else { [1.0, 0.0] };
        if self.upright {
            let foot = [at[0] - along[0] * width * 0.5, at[1], at[2] - along[1] * width * 0.5];
            let place = Place {
                faces: vec![Face::new(foot, along, width, depth)],
                ..Place::default()
            };
            return (place, into(along, at));
        }
        // turned by quarters it is laid as the ones beside it are; by anything between, as those turned alike
        let quarters = (along[1].atan2(along[0]) / std::f32::consts::FRAC_PI_2).round();
        let (s, c) = (quarters * std::f32::consts::FRAC_PI_2).sin_cos();
        let (s, c) = (s.round(), c.round());
        let rest = [along[0] * c + along[1] * s, along[1] * c - along[0] * s];
        let on = [at[0] * rest[0] + at[2] * rest[1], at[2] * rest[0] - at[0] * rest[1]];
        let size = if quarters as i32 % 2 == 0 { [width, depth] } else { [depth, width] };
        let floor = Floor::new([on[0] - size[0] * 0.5, on[1] - size[1] * 0.5], [on[0] + size[0] * 0.5, on[1] + size[1] * 0.5], at[1]);
        (Place { floors: vec![floor], ..Place::default() }, into([c, s], [on[0], at[1], on[1]]))
    }

    fn colour(x: Color) -> Option<(Colour, f32)> {
        (x.as_a_01() > 0.0).then(|| (Colour::new(x.as_r_01(), x.as_g_01(), x.as_b_01()), x.as_a_01()))
    }

    /// The made surface at `world`, made again when the design, its place or a field it is made by changed. It keeps the
    /// pattern it was first placed with when it moves.
    pub fn model(&mut self, world: &Matrix4x4) -> Option<&SurfaceModel> {
        let surface = self.surface.clone()?;
        // a new form is at the origin until the first transform walk, so that place is not kept
        if self.laid_at.is_none() && world.model[3][..3] != [0.0; 3] {
            self.laid_at = Some(*world);
        }
        let laid_at = self.laid_at.unwrap_or(*world);
        let seed = self.seed.max(1);
        let options = SurfaceOptions {
            seed: if self.approved_only { surface.file.approved_seed(seed) } else { seed },
            texels: if self.texels > 0.0 { self.texels } else { 16.0 },
            age: self.aged.then_some(self.age),
            over: self.over,
            lift: self.lift,
            tint: Self::colour(self.tint),
            ..Default::default()
        };
        let mut hasher = DefaultHasher::new();
        (surface.instance_id, options.seed, options.texels.to_bits(), options.age.map(f32::to_bits)).hash(&mut hasher);
        (self.over, self.upright, self.lift.to_bits(), self.walls.to_bits(), self.width.to_bits(), self.depth.to_bits()).hash(&mut hasher);
        (self.space.as_ref().map(|x| x.instance_id), self.own_place.as_ref().map(|x| x.1)).hash(&mut hasher);
        self.tint.hash(&mut hasher);
        laid_at.model.map(|x| x.map(f32::to_bits)).hash(&mut hasher);
        let key = hasher.finish();
        if self.model.is_none() || self.built_for != key {
            let (place, back) = self.place(&laid_at);
            self.model = Some(SurfaceModel::new(Arc::new(surface.lay(&place, &options))));
            self.back = back;
            self.built_for = key;
        }
        self.model.as_ref()
    }

    /// What it is like at a place in the form's own space; none before it was first drawn.
    pub fn at(&self, place: [f32; 3]) -> Option<SurfaceAt> {
        // the other way through `back`, which only turns and moves
        let m = &self.back.model;
        let d = [0, 1, 2].map(|i| place[i] - m[3][i]);
        let laid = [0, 1, 2].map(|i| d[0] * m[i][0] + d[1] * m[i][1] + d[2] * m[i][2]);
        Some(self.model.as_ref()?.surface.at(laid))
    }

    /// What it looks like at `world`.
    pub fn draw_calls(&mut self, world: &Matrix4x4) -> Vec<DrawCall> {
        let shadows = self.cast_shadows;
        if self.model(world).is_none() {
            return vec![];
        }
        let matrix = Matrix4x4::multiply(world, &self.back);
        self.model
            .as_ref()
            .map_or(vec![], |x| x.draw_calls(&matrix, shadows))
    }
}

// into the space whose x goes `along` over the ground and whose middle is `at`
fn into(along: [f32; 2], at: [f32; 3]) -> Matrix4x4 {
    let [c, s] = along;
    let on = [at[0] * c + at[2] * s, at[2] * c - at[0] * s];
    Matrix4x4::from_raw([[c, 0.0, -s, 0.0], [0.0, 1.0, 0.0, 0.0], [s, 0.0, c, 0.0], [-on[0], -at[1], -on[1], 1.0]])
}

impl FieldOverride for Surface {
    fn apply(&mut self, field: &str, value: &str) {
        let value = value.trim();
        match field {
            // an unknown name is ignored rather than panicking on the lookup
            "surface" => {
                if let Some(uid) = Assets::try_lookup_key_for_name(value) {
                    self.surface = Some(Assets::load_asset::<SurfaceAsset>(&uid));
                }
            }
            "space" => {
                if let Some(uid) = Assets::try_lookup_key_for_name(value) {
                    self.space = Some(Assets::load_asset::<SpaceAsset>(&uid));
                }
            }
            "width" => self.width = value.parse().unwrap_or(self.width),
            "depth" => self.depth = value.parse().unwrap_or(self.depth),
            "upright" => self.upright = value.parse().unwrap_or(self.upright),
            "walls" => self.walls = value.parse().unwrap_or(self.walls),
            "seed" => self.seed = value.parse().unwrap_or(self.seed),
            "approved_only" => self.approved_only = value.parse().unwrap_or(self.approved_only),
            "aged" => self.aged = value.parse().unwrap_or(self.aged),
            "age" => self.age = value.parse().unwrap_or(self.age),
            "texels" => self.texels = value.parse().unwrap_or(self.texels),
            "over" => self.over = value.parse().unwrap_or(self.over),
            "lift" => self.lift = value.parse().unwrap_or(self.lift),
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
            FieldState::new("upright", self.upright),
            FieldState::new("walls", self.walls),
            FieldState::new("seed", self.seed),
            FieldState::new("approved_only", self.approved_only),
            FieldState::new("aged", self.aged),
            FieldState::new("age", self.age),
            FieldState::new("texels", self.texels),
            FieldState::new("over", self.over),
            FieldState::new("lift", self.lift),
            FieldState::new("tint", self.tint),
            FieldState::new("cast_shadows", self.cast_shadows),
        ]
    }
}
