//! Making one texel after another. Everything it keeps is only so as not to work it out twice: a texel is the same whatever
//! was made before it.
use crate::make::chart::Chart;
use crate::make::crack_line::CrackLine;
use crate::make::cracks_near::CracksNear;
use crate::make::follows::Follows;
use crate::make::here::Here;
use crate::make::layer_plan::LayerPlan;
use crate::make::own_map::OwnMap;
use crate::make::piece_kept::PieceKept;
use crate::make::source::Source;
use crate::make::stand::Stand;
use crate::make::surface::Surface;
use crate::make::texel::Texel;
use crate::pieces::nearby::Nearby;
use crate::pieces::piece::Piece;
use crate::{Colour, LayerType};
use design_core::Lattice;
use design_core::maths::{V3, add, dot, floor, mul, sub};
use design_core::rng::Rng;
use std::collections::HashMap;
use std::rc::Rc;

// pieces and cells of cracks kept before it starts afresh
const KEPT: usize = 4096;
// lattices each layer has for its patterns, and the first of them after the surface's own
const EACH: usize = 6;
const FIRST: usize = 12;

pub struct Worker<'a> {
    surface: &'a Surface,
    lattices: Vec<Lattice>,
    pieces: HashMap<(usize, [i64; 2]), Rc<PieceKept>>,
    last: Option<((usize, [i64; 2]), Rc<PieceKept>)>,
    // of each layer
    cracks: Vec<CracksNear>,
    nearby: Nearby,
    // for looking across a joint, so that it does not lose the piece it came from
    across: Nearby,
    // which of each layer's spots or marks are near, and the square of the sheet that is for
    spots: Vec<(Option<(usize, [i32; 2])>, Vec<u32>)>,
    /// How much of each layer there was at the last texel.
    pub amounts: Vec<f32>,
    /// The piece there, and what it is like.
    pub piece: Option<(Piece, Rc<PieceKept>)>,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

// runs through a list of colours, from its first at 0 to its last at 1
fn along(colours: &[Colour], t: f32) -> Colour {
    let last = colours.len() - 1;
    let x = t.clamp(0.0, 1.0) * last as f32;
    let low = (x as usize).min(last);
    colours[low].mix(colours[(low + 1).min(last)], x - low as f32)
}

/// How near something `distance` away is, from 1 there to 0 at `reach`.
fn near(distance: f32, reach: f32) -> f32 {
    (1.0 - distance / reach).clamp(0.0, 1.0)
}

impl Worker<'_> {
    pub fn new(surface: &Surface) -> Worker<'_> {
        Worker {
            surface,
            lattices: vec![Lattice::default(); FIRST + surface.layers.len() * EACH],
            pieces: HashMap::new(),
            last: None,
            cracks: vec![CracksNear::default(); surface.layers.len()],
            spots: vec![(None, vec![]); surface.layers.len()],
            nearby: Nearby::default(),
            across: Nearby::default(),
            amounts: vec![0.0; surface.layers.len()],
            piece: None,
        }
    }

    // from 0 to 1, each as often as any other, changing over about `size` metres
    fn swell(&mut self, slot: usize, p: V3, size: f32, seed: u64) -> f32 {
        let k = 1.0 / size;
        let [x, y, z] = p.map(|x| x * k);
        // no wall or floor lies along the squares of either
        let wide = [0.6 * x + 0.48 * y - 0.64 * z, 0.8 * y + 0.6 * z + 0.31, 0.8 * x - 0.36 * y + 0.48 * z];
        let fine = [1.9 * x - 0.9 * y + 0.8 * z + 0.37, 1.1 * x + 1.7 * y - 0.9 * z, 1.0 * z * 1.9 + 0.7 * y - 0.6 * x + 0.71];
        let n = self.lattices[slot].noise(wide, seed) * 0.72 + self.lattices[slot + 1].noise(fine, seed ^ 0x2c1) * 0.28;
        // the noise gathers round its middle: this is how often it is less than `n`
        1.0 / (1.0 + (-6.1 * n).exp())
    }

    // from 0 to 1, changing over `size`
    fn tone(&mut self, slot: usize, p: V3, size: f32, seed: u64) -> f32 {
        self.lattices[slot].noise(mul(p, 1.0 / size), seed) * 0.5 + 0.5
    }

    fn here(&self, chart: usize, at: [f32; 2]) -> Here {
        let s = self.surface;
        let stand = s.charts[chart].stand(at, s.before);
        let mut own = [0.0; 6];
        let mut wall = f32::INFINITY;
        match &s.charts[chart] {
            Chart::Floor => {
                own[OwnMap::FacesUp as usize] = 1.0;
                if s.asks_walls {
                    let [walls, all] = s.walls.nearest(stand.ground);
                    wall = walls;
                    own[OwnMap::Foot as usize] = near(all, s.near);
                    own[OwnMap::Corner as usize] = near(walls, s.near);
                }
            }
            Chart::Wall { face, round, .. } => {
                own[OwnMap::Up as usize] = (stand.up / face.height).clamp(0.0, 1.0);
                own[OwnMap::Foot as usize] = near(stand.up, s.near);
                own[OwnMap::Top as usize] = near(face.height - stand.up, s.near);
                let ends = [stand.along.abs(), (face.width - stand.along).abs()];
                own[OwnMap::Corner as usize] = (0..2)
                    .filter(|i| round[*i].is_some() && face.ends[*i] == crate::End::Corner)
                    .map(|i| near(ends[i], s.near))
                    .fold(0.0, f32::max);
                own[OwnMap::Shade as usize] = face.shade.clamp(0.0, 1.0);
                if let (true, Some(skin)) = (s.asks_up, &s.skins[chart])
                    && let Some(normal) = skin.normal([stand.along, stand.up])
                {
                    own[OwnMap::FacesUp as usize] = normal[1].clamp(0.0, 1.0);
                }
            }
            Chart::Column { column, .. } => {
                let height = column.height();
                own[OwnMap::Up as usize] = (stand.up / height).clamp(0.0, 1.0);
                own[OwnMap::Foot as usize] = near(stand.up, s.near);
                own[OwnMap::Top as usize] = near(height - stand.up, s.near);
                own[OwnMap::Shade as usize] = column.shade.clamp(0.0, 1.0);
            }
        }
        let age = match (&s.age_by, &s.space) {
            (Some(map), Some(space)) => space.sample(map, stand.ground),
            _ => s.age,
        };
        Here { stand, own, age, wall }
    }

    fn read(&self, source: &Source, here: &Here) -> f32 {
        match (source, &self.surface.space) {
            (Source::Own(x), _) => here.own[*x as usize],
            (Source::Map(map), Some(space)) => space.sample(map, here.stand.ground),
            (Source::Map(_), None) => 0.0,
        }
    }

    /// What a map says at a texel.
    pub fn read_at(&self, source: &Source, chart: usize, at: [i32; 2]) -> f32 {
        let here = self.here(chart, at.map(|x| (x as f32 + 0.5) * self.surface.texel));
        self.read(source, &here)
    }

    // from 0 where a layer cannot be to 1 where nothing is in its way
    fn fits(&self, layer: &LayerPlan, here: &Here) -> f32 {
        let s = self.surface;
        let read = |source: &Source| self.read(source, here);
        let mut fits = 1.0f32;
        for (source, [lo, hi]) in &layer.needs {
            let x = read(source);
            let band = ((hi - lo) * 0.5).clamp(1e-4, 0.15);
            // an end of the whole range is no edge
            let low = if *lo <= 0.0 { 1.0 } else { (x - lo) / band };
            let high = if *hi >= 1.0 { 1.0 } else { (hi - x) / band };
            fits = fits.min(low).min(high);
        }
        if let Some(space) = &s.space {
            for (shape, distance) in &layer.clear {
                fits = fits.min((space.shapes[*shape].distance(here.stand.ground) - distance) / 0.3);
            }
        }
        if fits <= 0.0 {
            return 0.0;
        }
        for (source, [liked, weight]) in &layer.likes {
            fits *= (1.0 - weight * (read(source) - liked).abs()).max(0.0);
        }
        fits
    }

    fn find_piece(&mut self, chart: usize, at: [f32; 2]) -> Option<Piece> {
        let s = self.surface;
        if let Some(outlines) = s.skins[chart].as_ref().filter(|x| x.has_pieces()) {
            let c = &s.charts[chart];
            let stand = c.stand(at, 0.0);
            let rate = if let Chart::Wall { rate, .. } = c { *rate } else { 1.0 };
            return outlines.piece([stand.along, stand.up], |x| c.sheet(x), rate);
        }
        if s.over {
            return None;
        }
        let girth = if let Chart::Column { girth, .. } = &s.charts[chart] { Some(*girth) } else { None };
        Some(s.pattern.as_ref()?.at(at, girth, &mut self.nearby))
    }

    // what a piece is like, from its middle and its number
    fn know(&mut self, chart: usize, piece: &Piece) -> Rc<PieceKept> {
        let key = (chart, piece.id);
        if let Some((_, x)) = self.last.as_ref().filter(|x| x.0 == key) {
            return x.clone();
        }
        if self.pieces.len() > KEPT {
            self.pieces.clear();
        }
        let known = match self.pieces.get(&key) {
            Some(x) => x.clone(),
            None => {
                let new = Rc::new(self.learn(chart, piece));
                self.pieces.insert(key, new.clone());
                new
            }
        };
        self.last = Some((key, known.clone()));
        known
    }

    // a number for a place on a wall, the same from either side of a corner, so walls laid out alike still differ
    fn place_key(&self, chart: usize, stand: &Stand) -> u64 {
        match &self.surface.charts[chart] {
            Chart::Floor => 0,
            Chart::Wall { .. } => {
                let near = |x: f32| (x * 4.0).round() as i64 as u64;
                near(stand.place[0]).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ near(stand.place[2])
            }
            Chart::Column { key, .. } => *key,
        }
    }

    fn learn(&mut self, chart: usize, piece: &Piece) -> PieceKept {
        let s = self.surface;
        // the same from either side of a corner it goes round
        let [sin, cos] = s.pattern.as_ref().map_or([0.0, 1.0], |x| x.turn);
        let wide = piece.half[0] * cos.abs() + piece.half[1] * sin.abs() + s.gap;
        let here = self.here(chart, s.charts[chart].middle(piece.middle, wide));
        let key = Rng::new(&[s.key, piece.id[0] as u64, piece.id[1] as u64, self.place_key(chart, &here.stand)]).next();
        let mut rng = Rng::new(&[key, 1]);
        let look = &s.look;
        let pick = if look.chequer { (piece.id[0] + piece.id[1]).rem_euclid(look.colours.len().min(2) as i64) as usize } else { rng.pick(look.colours.len()) };
        let mut out = PieceKept {
            key,
            colour: look.colours[pick].shade(1.0 + look.vary * rng.signed()),
            offset: [rng.signed() * 40.0, rng.signed() * 40.0, rng.signed() * 40.0],
            ..Default::default()
        };
        for (n, layer) in s.layers.iter().enumerate() {
            let fits = match layer.kind {
                LayerType::Missing => self.fits(layer, &here),
                LayerType::Crack if layer.follows == Follows::Piece => self.fits(layer, &here),
                _ => continue,
            };
            let much = layer.amount(here.age) * fits;
            let roll = Rng::new(&[key, layer.key]).unit();
            if layer.kind == LayerType::Missing {
                let single = layer.single * layer.with_age.at(here.age) * fits;
                if self.swell(FIRST + n * EACH, here.stand.place, layer.size, layer.key) < much || roll < single {
                    out.gone |= 1 << n;
                }
            } else if roll < much {
                let mut rng = Rng::new(&[key, layer.key, 1]);
                let way = rng.unit() * std::f32::consts::TAU;
                let (sin, cos) = way.sin_cos();
                // from where a line through its middle leaves it, to the other side
                let r = (piece.half[0] / cos.abs().max(1e-4)).min(piece.half[1] / sin.abs().max(1e-4));
                let aside = rng.signed() * piece.half[0].min(piece.half[1]) * 0.35;
                let start = [-cos * r - sin * aside, -sin * r + cos * aside];
                out.cracks
                    .push((n, 0.35 + smooth((much - roll) / 0.25), CrackLine::crack(&mut rng, start, way, r * 2.4, layer.forks)));
            }
        }
        out
    }

    // adds what there is so far of the crack that starts in one square of the sheet
    fn crack_from(&self, chart: usize, n: usize, cell: [i32; 2], side: f32, out: &mut Vec<CrackLine>) {
        let layer = &self.surface.layers[n];
        let middle = self.surface.charts[chart].middle(cell.map(|x| (x as f32 + 0.5) * side), side * 0.5);
        let here = self.here(chart, middle);
        let much = layer.amount(here.age) * self.fits(layer, &here);
        let mut rng = Rng::new(&[layer.key, cell[0] as u64, cell[1] as u64, self.place_key(chart, &here.stand)]);
        let roll = rng.unit();
        if roll >= much {
            return;
        }
        let head = cell.map(|x| (x as f32 + 0.5 + rng.signed() * 0.4) * side);
        // down a wall, and any way over a floor
        let way = if chart == 0 { rng.unit() * std::f32::consts::TAU } else { std::f32::consts::FRAC_PI_2 + rng.signed() * 0.7 };
        let length = layer.size * (0.6 + 0.4 * rng.unit());
        let grown = 0.35 + smooth((much - roll) / 0.25);
        out.extend(
            CrackLine::crack(&mut rng, head, way, length, layer.forks)
                .into_iter()
                .filter(|x| x.at < grown),
        );
    }

    // the ground under the pieces: broad patches of its colours, strewn with small lumps
    fn base(&mut self, chart: usize, at: [f32; 2], p: V3) -> Colour {
        let s = self.surface;
        if let Some(own) = s.own {
            return own;
        }
        let c = if s.look.base.len() == 1 {
            s.look.base[0]
        } else {
            let wide = self.swell(0, p, s.look.base_size, s.key ^ 41);
            let fine = self.tone(2, p, s.look.base_size * 0.2, s.key ^ 42);
            along(&s.look.base, smooth((wide * 0.7 + fine * 0.3 - 0.15) / 0.7))
        };
        if s.look.grit > 0.0 && !s.over {
            const SIDE: f32 = 0.5;
            let cell = at.map(|x| (x / SIDE).floor() as i32);
            let mut rng = Rng::new(&[s.key ^ 43, chart.min(1) as u64, cell[0] as u64, cell[1] as u64]);
            if rng.unit() < s.look.grit {
                let middle = [0, 1].map(|i| (cell[i] as f32 + 0.25 + 0.5 * rng.unit()) * SIDE);
                let radius = 0.05 + 0.06 * rng.unit();
                if (at[0] - middle[0]).hypot((at[1] - middle[1]) * 1.3) < radius {
                    return c.shade(if at[1] < middle[1] { 1.16 } else { 0.86 });
                }
            }
        }
        c
    }

    // a piece or the joint round it, as it was laid
    fn laid(&mut self, piece: &Piece, kept: &PieceKept, p: V3, wall: f32, speck: f32) -> (Colour, f32) {
        let s = self.surface;
        let look = &s.look;
        let texel = s.texel;
        if wall < look.border {
            // a band of its own along the wall, cut from the rest by a line
            return if look.border - wall < s.gap.max(texel) { (look.joint, -s.gap * 0.3) } else { (look.border_colour.shade(0.97 + 0.06 * speck), 0.0) };
        }
        if piece.edge <= 0.0 {
            return (look.joint.shade(0.88 + 0.24 * speck), -(s.gap * 0.3).max(0.01));
        }
        let mut c = kept.colour;
        if look.veins > 0.0 {
            let q = add(p, kept.offset);
            let bend = self.tone(3, q, 0.7, s.key ^ 52) * 1.6;
            let line = ((q[0] * 0.8 + q[1] * 0.6 + q[2] * 0.5 + bend) * 2.2)
                .sin()
                .abs();
            c = c.mix(look.vein, look.veins * smooth(1.0 - line / 0.16));
        }
        if look.grain > 0.0 {
            let lines = [piece.local[0] / 0.9 + kept.offset[0], piece.local[1] / 0.045 + kept.offset[1], 0.5];
            let broad = [piece.local[0] / 2.0 + kept.offset[1], piece.local[1] / 0.16 + kept.offset[0], 0.5];
            let n = self.lattices[4].noise(lines, s.key ^ 57) * 0.6 + self.lattices[5].noise(broad, s.key ^ 58) * 0.4;
            c = c.shade(1.0 + look.grain * 0.45 * n);
        }
        c = c.shade(0.95 + 0.1 * speck);
        // the edge the light catches, and the one it does not
        if piece.edge < (texel * 1.4).max(s.gap * 0.5) {
            c = c.shade(if piece.lit { 1.0 + 0.7 * look.edge } else { 1.0 - look.edge });
        }
        if look.rivets > 0.0 {
            let radius = (look.rivets * 0.11).clamp(0.02, 0.06).max(texel * 0.75);
            let inset = radius * 2.2;
            let half = piece.half.map(|x| (x - inset).max(0.0));
            // the nearest of those spaced evenly along each side
            let along = |x: f32, half: f32| {
                let step = half * 2.0 / (half * 2.0 / look.rivets).round().max(1.0);
                if step <= 0.0 {
                    x
                } else {
                    x + half
                        - ((x + half) / step)
                            .round()
                            .clamp(0.0, (half * 2.0 / step).round())
                            * step
                }
            };
            let [x, y] = piece.local;
            let ends = [x.abs() - half[0], y.abs() - half[1]];
            for (dx, dy) in [(ends[0] * x.signum(), along(y, half[1])), (along(x, half[0]), ends[1] * y.signum())] {
                let far = dx.hypot(dy);
                if far < radius {
                    return (c.shade(if dx + dy < 0.0 { 1.0 + look.edge } else { 1.0 - look.edge * 0.6 }), radius * 0.6);
                }
                if far < radius + texel && dy > 0.0 {
                    c = c.shade(1.0 - look.edge * 0.8);
                }
            }
        }
        (c, 0.0)
    }

    // how far a patch of a layer that follows pieces is held back here; none where it cannot be
    fn held_back(&self, layer: &LayerPlan, piece: Option<&(Piece, Rc<PieceKept>)>, gone: bool) -> Option<f32> {
        let Some((piece, _)) = piece else { return Some(0.0) };
        // so that a patch always reaches back to the joint it came from
        let spread = layer.spread.min(layer.size * 0.35);
        match layer.follows {
            Follows::None => Some(0.0),
            // where the piece is gone all is open to it
            Follows::Joints => Some(if gone { 0.0 } else { piece.edge.max(0.0) / spread }),
            Follows::Piece => (!gone && piece.edge > 0.0).then_some(0.0),
            Follows::Edges => (!gone && piece.edge > 0.0).then_some(piece.edge / spread),
        }
    }

    // how plain a patch is: `much` is how much of the layer there may be, `held` how far it is held back
    #[allow(clippy::too_many_arguments)]
    fn patch(&mut self, n: usize, layer: &LayerPlan, p: V3, much: f32, held: f32, speck: f32) -> f32 {
        let soft = layer.soft.max(1e-3);
        if much * (1.0 + soft) <= held {
            return 0.0;
        }
        let u = self.swell(FIRST + n * EACH, p, layer.size, layer.key);
        let u = (u + layer.ragged * 0.3 * (speck - 0.5)).max(0.0);
        smooth((much * (1.0 + soft) - u - held) / soft)
    }

    // streaks down from the top of a wall or of a piece
    fn streaks(&mut self, n: usize, layer: &LayerPlan, chart: usize, here: &Here, piece: Option<&(Piece, Rc<PieceKept>)>, much: f32) -> f32 {
        let stand = &here.stand;
        let slot = FIRST + n * EACH;
        let (down, room, p) = match (layer.follows, piece) {
            (Follows::None, _) | (_, None) => {
                let height = match &self.surface.charts[chart] {
                    Chart::Floor => return 0.0,
                    Chart::Wall { face, .. } => face.height,
                    Chart::Column { column, .. } => column.height(),
                };
                (height - stand.up, height, stand.place)
            }
            (follows, Some((piece, kept))) => {
                if piece.edge <= 0.0 || kept.gone != 0 || (follows == Follows::Edges && piece.edge > layer.spread) {
                    return 0.0;
                }
                (piece.local[1] + piece.half[1], piece.half[1] * 2.0, add(stand.place, kept.offset))
            }
        };
        if down >= layer.length.min(room) {
            return 0.0;
        }
        // the same all the way down
        let flat = [p[0], if piece.is_some() && layer.follows != Follows::None { p[1] + down } else { 0.0 }, p[2]];
        let stretch = smooth((much * 1.25 - self.swell(slot, flat, layer.size * 9.0, layer.key)) / 0.25);
        if stretch <= 0.0 {
            return 0.0;
        }
        let long = layer.length.min(room) * (0.25 + 0.75 * self.swell(slot + 2, flat, layer.size * 2.0, layer.key ^ 2));
        let down = down / long.max(0.02);
        if down >= 1.0 {
            return 0.0;
        }
        // each is drawn out to a point: the further down, the less of it is left
        let line = self.swell(slot + 4, flat, layer.size, layer.key ^ 1) - 0.25 - 0.6 * down;
        stretch * smooth(line / (0.05 + 0.4 * (1.0 - layer.ragged))) * (1.0 - 0.6 * down)
    }

    // finds the spots of a layer near a point of the sheet, for those it needs not look at to cost nothing
    fn find_spots(&mut self, n: usize, layer: &LayerPlan, chart: usize, at: [f32; 2]) {
        const SIDE: f32 = 2.0;
        let cell = at.map(|x| floor(x / SIDE));
        if self.spots[n].0 == Some((chart, cell)) {
            return;
        }
        let middle = self.surface.charts[chart]
            .stand(cell.map(|x| (x as f32 + 0.5) * SIDE), 0.0)
            .place;
        let is_near = |place: V3, column: Option<usize>, reach: f32| match column {
            Some(x) => x == chart,
            None => {
                let d = sub(middle, place);
                dot(d, d) < (reach + SIDE).powi(2)
            }
        };
        let found = &mut self.spots[n];
        found.0 = Some((chart, cell));
        found.1.clear();
        if layer.kind == LayerType::Mark {
            found.1.extend((0..layer.marks.len() as u32).filter(|i| {
                let x = &layer.marks[*i as usize];
                is_near(x.spot.place, x.spot.column.map(|x| x.0), x.reach())
            }));
        } else if let Some(list) = &layer.spots {
            found.1.extend((0..list.len() as u32).filter(|i| {
                let x = &list[*i as usize];
                is_near(x.place, x.column.map(|x| x.0), layer.length + layer.size * 3.0)
            }));
        }
    }

    // streaks up or down from chosen spots
    fn plumes(&mut self, n: usize, layer: &LayerPlan, chart: usize, at: [f32; 2], here: &Here, much: f32) -> f32 {
        self.find_spots(n, layer, chart, at);
        let column = if let Chart::Column { .. } = self.surface.charts[chart] { Some(chart) } else { None };
        let mut most = 0.0f32;
        for i in 0..self.spots[n].1.len() {
            let Some(spot) = layer
                .spots
                .as_ref()
                .and_then(|x| x.get(self.spots[n].1[i] as usize))
            else {
                continue;
            };
            let (aside, down) = match (spot.column, column) {
                (Some((a, [round, up])), Some(b)) if a == b => (here.stand.along - round, up - here.stand.up),
                (None, None) => {
                    let d = sub(here.stand.place, spot.place);
                    if dot(d, design_core::maths::cross(spot.right, spot.down)).abs() > 0.1 {
                        continue;
                    }
                    (dot(d, spot.right), dot(d, spot.down))
                }
                _ => continue,
            };
            let far = if layer.rises { -down } else { down } / layer.length;
            if !(-0.12..1.0).contains(&far) {
                continue;
            }
            let rough = self.tone(FIRST + n * EACH, here.stand.place, layer.size * 1.2, layer.key) - 0.5;
            let grows = if layer.rises { 1.8 * far.max(0.0) } else { -0.5 * far.max(0.0) };
            let wide = layer.size * (1.0 + grows + (0.3 + 0.8 * layer.ragged) * rough) * 0.6;
            let across = 1.0 - aside.abs() / wide.max(0.01);
            most = most.max(smooth(across * 1.3) * smooth((1.0 - far) * 1.3) * smooth((far + 0.12) * 6.0));
        }
        most * much.sqrt()
    }

    // what stands on the surface colours it round its foot
    fn stained(&mut self, chart: usize, here: &Here, mut c: Colour, shown: &mut f32) -> Colour {
        let s = self.surface;
        for i in s.stains_near(here.stand.ground) {
            let stain = &s.stains[*i as usize];
            let mut d = sub(here.stand.place, stain.at);
            if chart == 0 {
                d[1] = 0.0;
            }
            let far = dot(d, d).sqrt() / stain.reach;
            if far >= 1.0 {
                continue;
            }
            let rough = self.tone(6, here.stand.place, (stain.reach * 0.35).max(0.05), s.key ^ 61);
            let much = smooth((1.0 - far) * 1.5 - 0.5 * rough) * stain.strength.clamp(0.0, 1.0);
            c = c.mix(stain.colour, much);
            *shown = shown.max(much);
        }
        if chart == 0 {
            for sheet in &s.stain_sheets {
                let uv = [0, 1].map(|i| (here.stand.ground[i] - sheet.min[i]) / (sheet.max[i] - sheet.min[i]));
                if uv.iter().all(|x| (0.0..1.0).contains(x)) {
                    let [r, g, b, a] = sheet.picture.sample(uv).map(|x| x as f32 / 255.0);
                    c = c.mix(Colour::new(r, g, b), a);
                    *shown = shown.max(a);
                }
            }
        }
        c
    }

    /// The texel `at` along and down a sheet, its `base` only when asked for.
    pub fn texel(&mut self, chart: usize, at: [i32; 2], with_base: bool) -> Texel {
        let s = self.surface;
        let k = s.texel;
        let middle = at.map(|x| (x as f32 + 0.5) * k);
        let here = self.here(chart, middle);
        let p = here.stand.place;
        let speck = Rng::new(&[s.key ^ 51, at[0] as u64, at[1] as u64]).unit();
        let piece = self
            .find_piece(chart, middle)
            .map(|x| (x, self.know(chart, &x)));
        let mut out = Texel::default();
        let mut base = None;
        if with_base {
            base = Some(self.base(chart, middle, p));
            out.base = base.unwrap_or_default();
        }
        // worked out only where it shows
        let mut ground = |x: &mut Self| *base.get_or_insert_with(|| x.base(chart, middle, p));
        // what is there with none of the layers on it
        let (stone, flat) = match &piece {
            Some((x, kept)) if !s.over => {
                let (c, height) = self.laid(x, kept, p, here.wall, speck);
                out.height = height;
                (c, kept.colour)
            }
            _ => {
                let c = ground(self).shade(0.95 + 0.1 * speck);
                (c, c)
            }
        };
        let gone = piece.as_ref().map_or(0, |x| x.1.gone);
        // the hollow a piece left
        let hollow = |x: &mut Self| if s.over { 0.5 } else { piece.as_ref().map_or(1.0, |(piece, _)| x.hollow(chart, middle, piece)) } * (0.95 + 0.1 * speck);
        let mut c = stone;
        if s.stains_over.is_none() {
            c = self.stained(chart, &here, c, &mut out.shown);
        }
        for (n, layer) in s.layers.iter().enumerate() {
            // of its own, so that a layer added or hidden changes no other
            let mut much = 0.0f32;
            let fits = self.fits(layer, &here);
            let most = layer.amount(here.age) * fits;
            let bound = layer.kind.is_on_pieces() && gone != 0;
            if most > 0.0 && !bound {
                let speck = Rng::new(&[layer.key, at[0] as u64, at[1] as u64]).unit();
                match layer.kind {
                    LayerType::Missing => {
                        if gone & 1 << n != 0 {
                            much = 1.0;
                            c = ground(self).shade(hollow(self));
                            out.gone = true;
                            out.height = -0.06;
                            out.shown = 1.0;
                        } else if layer.spill > 0.0 && gone == 0 && piece.is_some() {
                            // drifted over the pieces beside a patch
                            let u = self.swell(FIRST + n * EACH, p, layer.size, layer.key);
                            let far = (u - most) / (0.2 * layer.spill * (most * 10.0).min(1.0));
                            if far < 1.0 {
                                let drift = 0.6 * self.tone(FIRST + n * EACH + 2, p, 0.5, layer.key ^ 3) + 0.4 * speck;
                                if drift > 0.35 + 0.5 * far.max(0.0) {
                                    c = ground(self).shade(0.95 + 0.1 * speck);
                                    out.shown = 1.0;
                                }
                            }
                        }
                    }
                    LayerType::Crack => {
                        much = self.cracked(n, layer, chart, middle, piece.as_ref()) as u8 as f32;
                        let colour = layer.colours[0];
                        c = c.mix(colour, much * layer.strength);
                        if much > 0.0 {
                            out.height = -0.03;
                        }
                    }
                    LayerType::Chip => {
                        if let Some((x, kept)) = piece.as_ref().filter(|x| x.0.edge > 0.0) {
                            let u = self.swell(FIRST + n * EACH, add(p, kept.offset), layer.size * 1.6, layer.key);
                            // corners go first
                            let corner = near(x.other_edge, layer.size) * 0.3 * (most * 8.0).min(1.0);
                            let deep = layer.size * smooth((most * 1.2 + corner - u) / 0.35) * (1.0 + layer.ragged * (speck - 0.5));
                            if x.edge < deep {
                                much = 1.0;
                                // whatever lay on it went with it
                                c = flat
                                    .shade(0.86)
                                    .mix(layer.colours[0], layer.strength * (0.55 + 0.45 * x.edge / deep));
                                out.height = -(deep - x.edge) * 0.5;
                            }
                        }
                    }
                    LayerType::Stain | LayerType::Growth | LayerType::Dust | LayerType::Worn => {
                        let held = if layer.kind == LayerType::Dust { self.gathered(layer, piece.as_ref(), &here, gone != 0) } else { self.held_back(layer, piece.as_ref(), gone != 0) };
                        if let Some(held) = held {
                            let q = match (layer.follows, &piece) {
                                (Follows::Piece, Some((_, kept))) => add(p, kept.offset),
                                _ => p,
                            };
                            much = self.patch(n, layer, q, most, held, speck);
                        }
                        if much > 0.0 {
                            let slot = FIRST + n * EACH + 2;
                            let colour = match layer.kind {
                                LayerType::Growth => {
                                    // clumps of a few plain tones
                                    let tuft = self.tone(slot, p, 0.24, layer.key ^ 7);
                                    let steps = 3.0 * (layer.colours.len() - 1) as f32;
                                    along(&layer.colours, ((tuft * 0.75 + speck * 0.35) * (steps + 1.0)).floor() / steps.max(1.0))
                                }
                                LayerType::Dust => along(&layer.colours, self.tone(slot, p, 0.4, layer.key ^ 7) * 0.7 + speck * 0.3),
                                LayerType::Worn => layer.colours[0].mix(flat, 0.5),
                                _ => along(&layer.colours, if layer.colours.len() > 1 { self.swell(slot, p, layer.size * 1.7, layer.key ^ 7) } else { 0.0 }),
                            };
                            c = c.mix(colour, much * layer.strength);
                            if layer.kind == LayerType::Growth {
                                out.height = out.height.max(0.0) + 0.01 * much;
                            }
                        }
                    }
                    LayerType::Run => {
                        much = if layer.spots.is_some() { self.plumes(n, layer, chart, middle, &here, most) } else { self.streaks(n, layer, chart, &here, piece.as_ref(), most) };
                        if much > 0.0 {
                            let t = if layer.colours.len() > 1 { self.swell(FIRST + n * EACH, p, layer.size * 9.0, layer.key ^ 7) } else { 0.0 };
                            c = c.mix(along(&layer.colours, t), much * layer.strength);
                        }
                    }
                    LayerType::Mark => {
                        let column = if let Chart::Column { .. } = s.charts[chart] { Some(chart) } else { None };
                        self.find_spots(n, layer, chart, middle);
                        for i in 0..self.spots[n].1.len() {
                            let mark = &layer.marks[self.spots[n].1[i] as usize];
                            let Some((rgb, cover)) = mark.at(&here.stand, column, k) else { continue };
                            // where some of the paint is gone it is gone in flakes
                            let left = most >= 1.0 || self.swell(FIRST + n * EACH, p, 0.18, layer.key) * 0.8 + speck * 0.2 < most;
                            if left {
                                much = much.max(cover);
                                c = c.mix(Colour { rgb }, cover * layer.strength);
                            }
                        }
                    }
                }
                if !matches!(layer.kind, LayerType::Missing) {
                    out.shown = out.shown.max(much * layer.strength);
                }
                if matches!(layer.kind, LayerType::Crack | LayerType::Chip) {
                    out.broken = out.broken.max(much);
                }
            }
            self.amounts[n] = much;
            if s.stains_over == Some(n) {
                c = self.stained(chart, &here, c, &mut out.shown);
            }
        }
        if out.gone {
            out.broken = 1.0;
        }
        if let Some((tint, much)) = s.tint {
            c = c.mix(tint, much);
        }
        out.colour = c;
        self.piece = piece;
        out
    }

    // darker beside a piece that still stands
    fn hollow(&mut self, chart: usize, at: [f32; 2], piece: &Piece) -> f32 {
        let s = self.surface;
        let joint = s.gap * 0.5;
        let reach = s.gap.max(0.1);
        let far = piece.edge + joint;
        if far > reach {
            return 1.0;
        }
        let over = [0, 1].map(|i| at[i] + piece.out[i] * (far + joint + 0.01));
        std::mem::swap(&mut self.nearby, &mut self.across);
        let last = self.last.clone();
        let stands = self
            .find_piece(chart, over)
            .filter(|x| x.id != piece.id)
            .is_some_and(|x| self.know(chart, &x).gone == 0);
        self.last = last;
        std::mem::swap(&mut self.nearby, &mut self.across);
        if stands { 1.0 - 0.3 * (1.0 - far / reach) - 0.05 } else { 1.0 }
    }

    // dust lies in corners and along feet as well as where it follows the pieces
    fn gathered(&self, layer: &LayerPlan, piece: Option<&(Piece, Rc<PieceKept>)>, here: &Here, gone: bool) -> Option<f32> {
        // from 0 there to 1 where both are out of reach
        let open = 1.0 - here.own[OwnMap::Foot as usize].max(here.own[OwnMap::Corner as usize]);
        match (layer.follows, piece) {
            (Follows::None, _) | (_, None) => Some(open * 0.6),
            (Follows::Joints, _) => Some(self.held_back(layer, piece, gone)?.min(open * 2.1)),
            _ => self.held_back(layer, piece, gone),
        }
    }

    fn cracked(&mut self, n: usize, layer: &LayerPlan, chart: usize, at: [f32; 2], piece: Option<&(Piece, Rc<PieceKept>)>) -> bool {
        let half = layer.width.max(self.surface.texel * 1.1) * 0.5;
        if let Some((x, kept)) = piece {
            let there = match layer.follows {
                Follows::None => true,
                Follows::Piece => {
                    return x.edge > 0.0
                        && kept
                            .cracks
                            .iter()
                            .filter(|c| c.0 == n)
                            .any(|(_, grown, lines)| {
                                lines
                                    .iter()
                                    .any(|l| l.at < *grown && l.is_near(x.local, half))
                            });
                }
                Follows::Joints => x.edge <= 0.0,
                Follows::Edges => x.edge > 0.0 && x.edge < layer.spread,
            };
            if !there {
                return false;
            }
        }
        let side = layer.size * 1.25;
        // the few that pass close by, of all that can reach this far
        let close = side / 8.0;
        let spot = (chart, at.map(|x| floor(x / close)));
        if self.cracks[n].at != Some(spot) {
            let found = match self.cracks[n].spots.get(&spot) {
                Some(x) => x.clone(),
                None => {
                    let cell = at.map(|x| floor(x / side));
                    let all = match self.cracks[n].cells.get(&(chart, cell)) {
                        Some(x) => x.clone(),
                        None => {
                            let mut lines = vec![];
                            for k in 0..9 {
                                self.crack_from(chart, n, [cell[0] + k % 3 - 1, cell[1] + k / 3 - 1], side, &mut lines);
                            }
                            let lines = Rc::new(lines);
                            self.cracks[n].cells.insert((chart, cell), lines.clone());
                            lines
                        }
                    };
                    let middle = spot.1.map(|x| (x as f32 + 0.5) * close);
                    let near = all
                        .iter()
                        .filter(|x| x.is_near(middle, half + close * 0.75))
                        .copied()
                        .collect();
                    let near: Rc<Vec<CrackLine>> = Rc::new(near);
                    let kept = &mut self.cracks[n];
                    if kept.spots.len() > KEPT * 4 {
                        kept.spots.clear();
                        kept.cells.clear();
                    }
                    kept.spots.insert(spot, near.clone());
                    near
                }
            };
            self.cracks[n].at = Some(spot);
            self.cracks[n].lines = found;
        }
        self.cracks[n].lines.iter().any(|x| x.is_near(at, half))
    }
}
