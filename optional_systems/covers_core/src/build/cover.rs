use crate::build::elements::Elements;
use crate::build::layer_paint::HUES;
use crate::build::mean::from_linear;
use crate::build::paints::{Paints, is_made};
use crate::ground::land::Land;
use crate::grow::grower::Grower;
use crate::grow::layer_plan::LayerPlan;
use crate::grow::pattern_plan::PatternPlan;
use crate::{Colour, Cost, CoverAt, CoverFile, CoverMesh, CoverOptions, ElementType, Fix, Followed, Ground, NearFar, Picture, Sprig, Stain};
use placement_core::Placed;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How long a tile's side is, in metres.
pub const TILE: i32 = 4;

/// A design on its ground, ready to grow any piece of it. Making one is quick: nothing is grown until it is asked for.
#[derive(Debug, Clone)]
pub struct Cover {
    grower: Grower,
    paints: Paints,
    models: Vec<(String, crate::ModelMesh)>,
    layer_count: usize,
    pub near_far: NearFar,
    /// The trace it leaves, by the file's `leaves`; empty for none.
    pub leaves: String,
    /// What was out of range or missing, and what was done instead. The file's own are not here.
    pub fixes: Vec<Fix>,
}

impl Cover {
    pub fn new(file: &CoverFile, ground: &Ground, options: &CoverOptions) -> Cover {
        let mut fixes = vec![];
        let names = file.map_names();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let land = Land::new(ground, &file.ground, &names, options.seed, &mut fixes);
        let patterns: Vec<PatternPlan> = file
            .patterns
            .iter()
            .take(crate::MAX_PATTERNS)
            .map(|x| PatternPlan::new(x, &land, options.seed, &mut fixes))
            .collect();
        let turns: Vec<bool> = patterns.iter().map(PatternPlan::turns).collect();
        let names: Vec<String> = options
            .models
            .iter()
            .map(|x| if x.1.is_empty() { String::new() } else { x.0.clone() })
            .collect();
        let layers: Vec<LayerPlan> = (0..file.layers.len())
            .filter_map(|i| LayerPlan::new(file, i, &land, options.seed, &names, &turns, &mut fixes))
            .collect();
        for layer in file
            .layers
            .iter()
            .filter(|x| x.on && x.element() == Some(ElementType::Card))
        {
            let name = layer.text("picture");
            if !is_made(&name)
                && !options
                    .pictures
                    .iter()
                    .any(|x| x.0 == name && x.1.width > 0)
            {
                fixes.push(Fix::new(&format!("layers/{}/picture", layer.id), format!("there is no picture `{name}`; made round")));
            }
        }
        Cover {
            grower: Grower { land, patterns, layers },
            paints: Paints::new(file, options),
            models: options.models.clone(),
            layer_count: file.layers.len(),
            near_far: NearFar::new(file, options),
            leaves: file.text("leaves"),
            fixes,
        }
    }

    /// The picture every tile is coloured from.
    pub fn picture(&self) -> &Picture {
        &self.paints.picture
    }

    /// The corner of the ground and the one across from it; none when it has no end.
    pub fn bounds(&self) -> Option<([f32; 2], [f32; 2])> {
        let space = self.grower.land.space.as_ref()?;
        let size = space.size();
        Some((space.origin, [space.origin[0] + size[0], space.origin[1] + size[1]]))
    }

    /// How high the ground is.
    pub fn ground_at(&self, at: [f32; 2]) -> f32 {
        self.grower.land.height(at)
    }

    /// The way the ground faces.
    pub fn ground_normal(&self, at: [f32; 2]) -> [f32; 3] {
        self.grower.land.normal(at)
    }

    /// Whether the ground is open there.
    pub fn is_open(&self, at: [f32; 2]) -> bool {
        match &self.grower.land.space {
            Some(space) => space.square_at(at).is_some_and(|x| space.is_open(x)),
            None => true,
        }
    }

    /// Whether anything can be rooted in a tile: false where all its ground is closed, or past the ground's end.
    pub fn has_ground(&self, tile: [i32; 2]) -> bool {
        let Some(space) = &self.grower.land.space else { return true };
        if space.squares() == 0 {
            return false;
        }
        let range = |i: usize, count: usize| {
            let square = |x: i32| (((x * TILE) as f32 - space.origin[i]) / space.square).floor();
            (square(tile[i]).max(0.0) as usize)..((square(tile[i] + 1) + 1.0).max(0.0) as usize).min(count)
        };
        range(1, space.depth).any(|v| range(0, space.width).any(|u| space.is_open(v * space.width + u)))
    }

    /// Every tile with ground in it, in rows; none when the ground has no end.
    pub fn tiles(&self) -> Vec<[i32; 2]> {
        let Some((lo, hi)) = self.bounds() else { return vec![] };
        let from = lo.map(|x| (x / TILE as f32).floor() as i32);
        let to = hi.map(|x| (x / TILE as f32).ceil() as i32);
        (from[1]..to[1])
            .flat_map(|z| (from[0]..to[0]).map(move |x| [x, z]))
            .filter(|x| self.has_ground(*x))
            .collect()
    }

    /// Where the positions of a tile's mesh are measured from.
    pub fn origin(&self, tile: [i32; 2]) -> [f32; 3] {
        [(tile[0] * TILE) as f32, 0.0, (tile[1] * TILE) as f32]
    }

    /// How far `eye` is from the nearest part of a tile.
    pub fn distance(&self, tile: [i32; 2], eye: [f32; 3]) -> f32 {
        let gap = |i: usize, x: f32| {
            let from = (tile[i] * TILE) as f32;
            (from - x).max(x - from - TILE as f32).max(0.0)
        };
        let half = TILE as f32 * 0.5;
        let middle = [0, 1].map(|i| (tile[i] * TILE) as f32 + half);
        // over the ground, less the reach of a hill inside the tile
        let over = ((eye[1] - self.ground_at(middle)).abs() - half).max(0.0);
        let (dx, dz) = (gap(0, eye[0]), gap(1, eye[2]));
        (dx * dx + dz * dz + over * over).sqrt()
    }

    /// The tiles `eye` can see anything of, each with its step in `near_far`.
    pub fn in_reach(&self, eye: [f32; 3]) -> Vec<([i32; 2], usize)> {
        if !eye.iter().all(|x| x.is_finite()) {
            return vec![];
        }
        let far = self.near_far.far;
        let tile = |x: f32| (x / TILE as f32).floor() as i32;
        let (mut from, mut to) = ([tile(eye[0] - far), tile(eye[2] - far)], [tile(eye[0] + far), tile(eye[2] + far)]);
        if let Some((lo, hi)) = self.bounds() {
            for i in 0..2 {
                from[i] = from[i].max(tile(lo[i]));
                to[i] = to[i].min(tile(hi[i]));
            }
        }
        (from[1]..=to[1])
            .flat_map(|z| (from[0]..=to[0]).map(move |x| [x, z]))
            .filter_map(|x| Some((x, self.near_far.at(self.distance(x, eye))?)))
            .filter(|x| self.has_ground(x.0))
            .collect()
    }

    /// Every element rooted in the square metre whose corner is at `square`. The same whatever is built round it.
    pub fn square(&self, square: [i32; 2]) -> Vec<Sprig> {
        let mut out = vec![];
        self.grower.square(square, 1.0, &mut out);
        out
    }

    /// Every element of a tile. Keep them to make its other steps without growing it again.
    pub fn grow(&self, tile: [i32; 2]) -> Vec<Sprig> {
        self.grow_to(tile, 1.0)
    }

    fn grow_to(&self, tile: [i32; 2], last: f32) -> Vec<Sprig> {
        let mut out = vec![];
        for z in 0..TILE {
            for x in 0..TILE {
                self.grower
                    .square([tile[0] * TILE + x, tile[1] * TILE + z], last, &mut out);
            }
        }
        out
    }

    /// The mesh of `sprigs` as they are drawn at a step, its positions measured from `origin`.
    pub fn mesh(&self, sprigs: &[Sprig], origin: [f32; 3], step: usize) -> CoverMesh {
        let mut mesh = CoverMesh {
            layers: vec![Cost::default(); self.layer_count],
            ..Default::default()
        };
        let Some(step) = self.near_far.steps.get(step).copied() else { return mesh };
        // enough for most, so it seldom grows
        mesh.vertices.reserve(sprigs.len() * 5);
        mesh.indices.reserve(sprigs.len() * 15);
        for layer in &self.grower.layers {
            let mut elements = Elements {
                mesh: &mut mesh,
                layer,
                paint: &self.paints.layers[layer.index],
                models: &self.models,
                step,
                origin,
            };
            for sprig in sprigs.iter().filter(|x| x.layer as usize == layer.index) {
                elements.add(sprig);
            }
        }
        mesh
    }

    /// The mesh of a tile at a step.
    pub fn tile(&self, tile: [i32; 2], step: usize) -> CoverMesh {
        // what is gone by then need not be grown
        let last = self.near_far.steps.get(step).map_or(0.0, |x| x.last_rank());
        self.mesh(&self.grow_to(tile, last), self.origin(tile), step)
    }

    /// The meshes of several tiles, worked out on all of the machine's cores. The same as one by one.
    pub fn build(&self, tiles: &[([i32; 2], usize)]) -> Vec<CoverMesh> {
        each(tiles, |(tile, step)| self.tile(*tile, *step))
    }

    /// What grows at a place, as it is before chance varies it.
    pub fn at(&self, x: f32, z: f32) -> CoverAt {
        self.grower.at([x, z])
    }

    /// What the file's `pattern`th field says at a place.
    pub fn pattern_at(&self, pattern: usize, x: f32, z: f32) -> Option<Followed> {
        let pattern = self.grower.patterns.get(pattern)?;
        Some(pattern.read(&self.grower.land, [x, 0.0, z], [x, z]))
    }

    /// About how many elements the whole ground has; none when it has no end.
    pub fn count(&self) -> Option<usize> {
        let (lo, hi) = self.bounds()?;
        let steps = [0, 1].map(|i| ((hi[i] - lo[i]).ceil() as usize).clamp(1, 256));
        let size = [0, 1].map(|i| (hi[i] - lo[i]) / steps[i] as f32);
        let rows: Vec<usize> = (0..steps[1]).collect();
        let sums = each(&rows, |v| {
            (0..steps[0])
                .map(|u| {
                    let at = [lo[0] + (u as f32 + 0.5) * size[0], lo[1] + (*v as f32 + 0.5) * size[1]];
                    self.grower
                        .layers
                        .iter()
                        .map(|x| x.density.value * self.grower.spot(x, at).share)
                        .sum::<f32>()
                })
                .sum::<f32>()
        });
        Some((sums.iter().sum::<f32>() * size[0] * size[1]).round() as usize)
    }

    /// The stain of the ground from `min` to `max`, `per_metre` pixels to a metre; fewer where that would pass 2048 a side.
    pub fn stain(&self, min: [f32; 2], max: [f32; 2], per_metre: f32) -> Stain {
        let size = [0, 1].map(|i| max[i] - min[i]);
        if !size.iter().all(|x| x.is_finite() && *x > 0.0) {
            return Stain::default();
        }
        let per_metre = if per_metre.is_finite() { per_metre.max(0.01) } else { 4.0 };
        let [w, h] = size.map(|x| (x * per_metre).round().clamp(1.0, 2048.0) as u32);
        let rows: Vec<u32> = (0..h).collect();
        let rows = each(&rows, |v| {
            (0..w)
                .flat_map(|u| self.stain_at([min[0] + (u as f32 + 0.5) / w as f32 * size[0], min[1] + (*v as f32 + 0.5) / h as f32 * size[1]]))
                .collect::<Vec<u8>>()
        });
        Stain {
            picture: Picture { width: w, height: h, rgba: rows.concat() },
            min,
            max,
        }
    }

    /// The colour the ground takes at a place, and in its alpha how far it takes it.
    pub fn stain_at(&self, at: [f32; 2]) -> [u8; 4] {
        let mut sum = [0.0f32; 3];
        let mut weight = 0.0;
        let mut bare = 1.0;
        for layer in &self.grower.layers {
            let (usual, spot) = self.grower.usual(layer, at);
            if usual.hides <= 0.0 || layer.stain <= 0.0 {
                continue;
            }
            let mean = &self.paints.layers[layer.index].mean;
            let colour = match layer.colour_by {
                Some(i) => {
                    let x = spot.patterns[i].level * (HUES - 1) as f32;
                    let low = x as usize;
                    let high = (low + 1).min(HUES - 1);
                    [0, 1, 2].map(|k| mean[low][k] + (mean[high][k] - mean[low][k]) * (x - low as f32))
                }
                // an even mix of its pairs
                None => {
                    let last = (layer.pairs.max(2) - 1) as f32;
                    let of = |n: usize| mean[(n as f32 / last * (HUES - 1) as f32).round() as usize];
                    [0, 1, 2].map(|k| (0..layer.pairs).map(|n| of(n)[k]).sum::<f32>() / layer.pairs as f32)
                }
            };
            (0..3).for_each(|k| sum[k] += colour[k] * usual.hides);
            weight += usual.hides;
            bare *= 1.0 - usual.hides * layer.stain;
        }
        if weight <= 0.0 {
            return [0; 4];
        }
        let [r, g, b] = Colour { rgb: sum.map(|x| from_linear(x / weight)) }.bytes();
        [r, g, b, ((1.0 - bare) * 255.0).round() as u8]
    }

    /// How thickly it grows on each square of its space, as the trace `leaves` names. None without a space or a name.
    pub fn trace(&self) -> Option<(String, Arc<Vec<f32>>)> {
        let space = self
            .grower
            .land
            .space
            .as_ref()
            .filter(|_| !self.leaves.is_empty())?;
        let rows: Vec<usize> = (0..space.depth).collect();
        let rows = each(&rows, |v| {
            (0..space.width)
                .map(|u| self.grower.at(space.centre(v * space.width + u)).thick)
                .collect::<Vec<f32>>()
        });
        Some((self.leaves.clone(), Arc::new(rows.concat())))
    }

    /// Adds its trace to what is placed, for a cover or a placement that comes after it to read.
    pub fn leave_in(&self, placed: &mut Placed) {
        if let Some((name, values)) = self.trace() {
            placed.traces.insert(name, values);
        }
    }
}

// `make` for each of `list`, in its order, shared out between the machine's cores
fn each<T: Sync, R: Send>(list: &[T], make: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism()
        .map_or(1, |x| x.get())
        .min(8)
        .min(list.len());
    if cores <= 1 {
        return list.iter().map(make).collect();
    }
    let next = AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|scope| {
        let work = || {
            let mut own = vec![];
            while let Some((i, x)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, list.get(i)?))) {
                own.push((i, make(x)));
            }
            own
        };
        let threads: Vec<_> = (0..cores).map(|_| scope.spawn(work)).collect();
        threads
            .into_iter()
            .flat_map(|x| x.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}
