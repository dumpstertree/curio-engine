//! Growing the elements of a square metre from its place, the layers and the seed, and nothing else.
use crate::build::layer_paint::{HUES, SHADES};
use crate::ground::land::Land;
use crate::ground::soil::Soil;
use crate::grow::followed::Followed;
use crate::grow::layer_plan::LayerPlan;
use crate::grow::number_plan::NumberPlan;
use crate::grow::pattern_plan::PatternPlan;
use crate::grow::source::Source;
use crate::grow::spot::Spot;
use crate::grow::swells::swells;
use crate::{CoverAt, ElementType, Form, LayerAt, MAX_PATTERNS, Root, Sprig};
use design_core::maths::{UP, V3, add, cross, flatten, mul, norm, norm_or, perpendicular};
use design_core::rng::Rng;

// each further point falls in the largest gap the ones before it left (Roberts' R2 sequence), so any first few of them
// are as evenly spread as all of them, and more or fewer never move those that stay
const EVEN: [f64; 2] = [0.754_877_666_246_693, 0.569_840_290_998_053];
// how short it is where it begins to thin
const SHORT: f32 = 0.35;
// the share of an edge over which it thins; the rest is where it grows taller
const THINS: f32 = 0.4;
// how much more upright things hide than they cover, seen from standing height some way off
const SEEN_ACROSS: f32 = 2.5;

/// A cover's layers and patterns over its ground.
#[derive(Debug, Clone)]
pub struct Grower {
    pub land: Land,
    /// The ground's own colours, where something was given to ask.
    pub soil: Option<Soil>,
    pub patterns: Vec<PatternPlan>,
    pub layers: Vec<LayerPlan>,
}

impl Grower {
    fn read(&self, source: &Source, patterns: &[Followed], at: [f32; 2]) -> f32 {
        match source {
            Source::Pattern(i) => patterns[*i].level,
            Source::Map(map) => self.land.sample(map, at),
        }
    }

    pub fn spot(&self, layer: &LayerPlan, at: [f32; 2]) -> Spot {
        let mut spot = Spot {
            patterns: [Followed::default(); MAX_PATTERNS],
            share: 0.0,
            tall: 0.0,
        };
        // from 0 where it cannot grow to 1 where nothing is in its way
        let mut fits = 1.0f32;
        let edge = layer.edge.max(1e-3);
        if let Some(closed) = &layer.closed {
            fits = self.land.inside(at, edge, closed) / edge;
        }
        if let Some(space) = &self.land.space {
            for (shape, distance, near) in &layer.clear {
                if fits > 0.0 && space.square_at(at).is_some_and(|x| near.has(x)) {
                    fits = fits.min((space.shapes[*shape].distance(at) - distance) / edge);
                }
            }
        }
        if layer.gaps > 0.0 && fits > 0.0 {
            let k = 1.0 / layer.gap_size;
            let n = 0.5 + swells([at[0] * k, 0.0, at[1] * k], layer.key ^ 0x6a) * 0.5;
            fits = fits.min((n - layer.gaps) / (layer.gaps * 1.5).min(0.25));
        }
        if fits <= 0.0 {
            return spot;
        }
        for &i in &layer.reads {
            spot.patterns[i] = self.patterns[i].read(&self.land, [at[0], 0.0, at[1]], at);
        }
        for (source, [lo, hi]) in &layer.needs {
            let x = self.read(source, &spot.patterns, at);
            let band = ((hi - lo) * 0.5).clamp(1e-4, 0.15);
            // an end of the whole range is no edge
            let low = if *lo <= 0.0 { 1.0 } else { (x - lo) / band };
            let high = if *hi >= 1.0 { 1.0 } else { (hi - x) / band };
            fits = fits.min(low).min(high);
        }
        if fits <= 0.0 {
            return spot;
        }
        let mut share = (fits / THINS).min(1.0);
        for (source, [liked, weight]) in &layer.likes {
            let x = self.read(source, &spot.patterns, at);
            share *= (1.0 - weight * (x - liked).abs()).max(0.0);
        }
        if let Some(by) = layer.density.by {
            share *= spot.patterns[by].times;
        }
        spot.share = share;
        spot.tall = SHORT + (1.0 - SHORT) * ((fits - THINS) / (1.0 - THINS)).clamp(0.0, 1.0);
        spot
    }

    // the most a pattern can raise the density to, as a multiple of the layer's own
    fn most(&self, layer: &LayerPlan) -> f32 {
        layer
            .density
            .by
            .map_or(1.0, |i| self.patterns[i].highest())
            .max(1e-3)
    }

    /// Adds the elements rooted by the square metre whose corner is at `square`, up to the rank `last`: 1 is all of them.
    /// Tufts can draw one a little past its side.
    pub fn square(&self, square: [i32; 2], last: f32, out: &mut Vec<Sprig>) {
        for layer in &self.layers {
            let most = self.most(layer);
            let full = layer.density.value * most;
            let cell = [layer.key, square[0] as u32 as u64, square[1] as u32 as u64];
            let mut own = Rng::new(&cell);
            let start = [own.unit() as f64, own.unit() as f64];
            // part of one more, by chance
            let count = full as u32 + own.chance(full.fract()) as u32;
            for n in 0..count {
                // none after it can have a lower rank than this
                if n as f32 > last * full.max(1.0) {
                    break;
                }
                let mut rng = Rng::new(&[cell[0], cell[1], cell[2], n as u64]);
                let loose = 0.4 / ((n + 1) as f32).sqrt();
                let along = |k: usize, rng: &mut Rng| (start[k] + EVEN[k] * n as f64).fract() as f32 + rng.signed() * loose;
                let mut at = [square[0] as f32 + along(0, &mut rng), square[1] as f32 + along(1, &mut rng)];
                if layer.clump > 0.0 {
                    at = tuft(layer, at);
                }
                let spot = self.spot(layer, at);
                let rank = (n as f32 + rng.unit()) / full.max(1.0);
                let share = spot.share / most;
                if share > 0.0 && rank < share && rank / share <= last {
                    out.push(self.sprig(layer, at, &spot, rank / share, &mut rng));
                }
            }
        }
    }

    fn sprig(&self, layer: &LayerPlan, at: [f32; 2], spot: &Spot, rank: f32, rng: &mut Rng) -> Sprig {
        let patterns = &spot.patterns;
        let mut size = |x: &NumberPlan| x.at(rng.signed(), patterns);
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| size(&layer.sizes[i]));
        let normal = self.land.normal(at);
        let turn = rng.unit() * std::f32::consts::TAU;
        // with a way to go by, only a little to either side of it
        let way = match layer.way.and_then(|i| patterns[i].way) {
            Some(way) => way + rng.signed() * 0.35,
            None => turn,
        };
        let (s, cos) = way.sin_cos();
        // up a slope it grows between straight up and square to the ground
        let up = if layer.element == ElementType::Strand { norm(add(UP, normal)) } else { normal };
        let ahead = norm_or(flatten([s, 0.0, cos], up), perpendicular(up));
        let form = match layer.element {
            ElementType::Strand => Form::Strand {
                height: a * spot.tall,
                width: b,
                bend: c.clamp(0.0, 1.0),
                curl: d.clamp(0.0, 1.0),
                facing: (rng.unit() - 0.5) * std::f32::consts::PI,
            },
            ElementType::Card => Form::Card { size: a * spot.tall, upright: b.clamp(0.0, 1.0) },
            ElementType::Chip => Form::Chip {
                size: a * spot.tall,
                long: b.max(1.0),
                thick: c.max(0.0),
                tilt: if rng.chance(layer.flat) { d.clamp(0.0, 90.0).to_radians() } else { rng.unit() * std::f32::consts::PI },
            },
            ElementType::Model => Form::Model {
                size: a * spot.tall,
                tilt: b.clamp(0.0, 90.0).to_radians(),
                which: pick(&layer.models, rng.unit()),
            },
        };
        let (hue, shade) = (self.hue(layer, patterns, rng), rng.pick(SHADES) as u8);
        Sprig {
            layer: layer.index as u16,
            root: Root {
                place: [at[0], self.land.height(at), at[1]],
                up,
                normal,
                ahead,
            },
            form,
            hue,
            shade,
            ground: match &self.soil {
                Some(soil) if layer.blends => soil.nearest(at),
                _ => [0; 2],
            },
            rank,
            phase: rng.unit(),
            stiffness: layer.stiffness,
        }
    }

    fn hue(&self, layer: &LayerPlan, patterns: &[Followed], rng: &mut Rng) -> u8 {
        let last = (HUES - 1) as f32;
        match layer.colour_by {
            // a step up or down by chance, so the columns do not show as bands
            Some(i) => (patterns[i].level * last + rng.unit()).min(last) as u8,
            None => (rng.pick(layer.pairs) as f32 / (layer.pairs.max(2) - 1) as f32 * last).round() as u8,
        }
    }

    /// How much of `layer` usually grows at `at`, and what it finds there.
    pub fn usual(&self, layer: &LayerPlan, at: [f32; 2]) -> (LayerAt, Spot) {
        let spot = self.spot(layer, at);
        let density = layer.density.value * spot.share;
        let usual = |i: usize| layer.sizes[i].usual(&spot.patterns);
        let size = usual(0) * spot.tall;
        // how much of the ground one hides
        let area = match layer.element {
            ElementType::Strand => size * usual(1) * (1.0 - layer.taper * 0.5) * SEEN_ACROSS,
            ElementType::Card => size * size * 0.6 * (1.0 + (SEEN_ACROSS - 1.0) * usual(1).min(1.0)),
            ElementType::Chip => size * size / usual(1).max(1.0) * 0.7,
            ElementType::Model => size * size * 0.5,
        };
        let at = LayerAt {
            id: layer.id.clone(),
            density,
            size,
            hides: 1.0 - (-density * area).exp(),
        };
        (at, spot)
    }

    pub fn at(&self, at: [f32; 2]) -> CoverAt {
        let mut out = CoverAt::default();
        let mut bare = 1.0;
        let mut most = 0.0;
        for layer in &self.layers {
            let (x, _) = self.usual(layer, at);
            if x.density <= 0.0 {
                continue;
            }
            // what lies on the ground is no height to hide in
            let stands = match layer.element {
                ElementType::Strand | ElementType::Model => x.size,
                ElementType::Card => x.size * layer.sizes[1].value.min(1.0),
                ElementType::Chip => x.size * layer.sizes[2].value,
            };
            out.height = out.height.max(stands);
            out.density += x.density;
            bare *= 1.0 - x.hides;
            if x.hides > most {
                most = x.hides;
                out.kind = Some(x.id.clone());
            }
            out.layers.push(x);
        }
        out.thick = 1.0 - bare;
        out
    }
}

fn pick(list: &[(usize, f32)], at: f32) -> u16 {
    let mut left = at * list.iter().map(|x| x.1).sum::<f32>();
    for (i, (_, weight)) in list.iter().enumerate() {
        if left < *weight {
            return i as u16;
        }
        left -= weight;
    }
    list.len().saturating_sub(1) as u16
}

// drawn toward the nearest tuft, whose place also depends on nothing but where it is
fn tuft(layer: &LayerPlan, at: [f32; 2]) -> [f32; 2] {
    let size = layer.clump_size;
    let base = at.map(|x| (x / size).floor());
    let mut best = (f32::MAX, at);
    for dz in -1..=1 {
        for dx in -1..=1 {
            let cell = [base[0] + dx as f32, base[1] + dz as f32];
            let mut rng = Rng::new(&[layer.key, 0x7f, cell[0] as i32 as u32 as u64, cell[1] as i32 as u32 as u64]);
            let middle = [(cell[0] + rng.unit()) * size, (cell[1] + rng.unit()) * size];
            let far = (middle[0] - at[0]).powi(2) + (middle[1] - at[1]).powi(2);
            if far < best.0 {
                best = (far, middle);
            }
        }
    }
    let pull = layer.clump * 0.8;
    [0, 1].map(|i| at[i] + (best.1[i] - at[i]) * pull)
}

/// The way across, for an element that faces `turn` radians from `ahead`.
pub fn across(root: &Root, turn: f32) -> V3 {
    let side = cross(root.up, root.ahead);
    let (s, c) = turn.sin_cos();
    add(mul(side, c), mul(root.ahead, s))
}
