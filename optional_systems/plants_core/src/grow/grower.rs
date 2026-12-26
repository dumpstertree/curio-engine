use crate::grow::maths::{DOWN, UP, V3, add, cross, dot, flatten, len, lerp, mul, norm, norm_or, perpendicular, rotate, sub};
use crate::grow::noise::{noise, noise3};
use crate::grow::rng::{Rng, hash};
use crate::{Colour, Crown, Fix, GrowOptions, Hold, LayerFile, LayerType, MarkedPoint, ModelPlacement, Obstacle, PlantFile, Ribbon, Setting, Skeleton, Sprite, SpriteForm, Stem, StemPoint, Surface, Value};

const MAX_STEMS: usize = 20_000;
const MAX_SPRITES: usize = 120_000;

/// Grows a `Skeleton` from a plant: every random choice comes from the seed and the id of the layer making it.
pub struct Grower<'a> {
    pub plant: &'a PlantFile,
    pub options: &'a GrowOptions,
    /// Every layer, parents first, and how deep each is.
    pub layers: Vec<&'a LayerFile>,
    pub depths: Vec<usize>,
    pub seed: u64,
    pub age: f32,
    pub leafiness: f32,
    pub health: f32,
    pub season: f32,
    pub moss: f32,
    pub sun: V3,
    pub crown: Crown,
    /// The whole plant's size; everything below is in the plant's space before it is scaled.
    pub scale: f32,
    pub bounds: Option<(V3, V3)>,
    pub clear_below: Option<f32>,
    pub obstacles: Vec<Obstacle>,
    pub surfaces: Vec<Surface>,
    pub tint: Option<(Colour, f32)>,
    pub skeleton: Skeleton,
    pub fixes: Vec<Fix>,
    max_depth: usize,
    branch_sway: Value,
}

impl<'a> Grower<'a> {
    pub fn new(plant: &'a PlantFile, options: &'a GrowOptions) -> Grower<'a> {
        let walked = plant.all_layers();
        let max_depth = walked.iter().map(|(_, d)| *d).max().unwrap_or(0);
        let seed = options.seed;
        let mut rng = Rng::new(&[seed, hash("plant")]);
        let state = options.state.as_deref().and_then(|x| plant.state(x));
        let mut fixes = vec![];
        if let (Some(name), None) = (&options.state, state) {
            fixes.push(Fix::new("states", format!("the plant has no state `{name}`; grew it as it is")));
        }
        let pick = |field: &str, given: Option<f32>| {
            given
                .or_else(|| state.and_then(|x| x.get(field)))
                .unwrap_or_else(|| plant.number(field))
                .clamp(0.0, 1.0)
        };
        let scale = options
            .scale
            .unwrap_or_else(|| plant.value("scale").varied(rng.signed(), false))
            .clamp(0.01, 100.0);
        let sun = match (options.surroundings.sun, plant.get("sun")) {
            (Some(x), _) => x,
            (None, Setting::Numbers(x)) if x.len() == 3 => [x[0], x[1], x[2]],
            _ => [0.2, 1.0, 0.3],
        };
        let crown = Crown::new(plant, plant.value("crown.height").varied(rng.signed(), false), plant.value("crown.width").varied(rng.signed(), false), plant.value("crown.base").varied(rng.signed(), false));
        let s = options.surroundings.clone();
        let down = |v: V3| mul(v, 1.0 / scale);
        let tint = options.tint.or_else(|| match plant.get("tint") {
            Setting::Colour(Some(c)) => Some((c, plant.number("tint_amount"))),
            _ => None,
        });
        Grower {
            plant,
            options,
            layers: walked.iter().map(|(x, _)| *x).collect(),
            depths: walked.iter().map(|(_, d)| *d).collect(),
            seed,
            age: pick("age", options.age),
            leafiness: pick("leafiness", options.leafiness),
            health: pick("health", None),
            season: pick("season", options.season),
            moss: pick("moss", None),
            sun: norm_or(sun, UP),
            crown,
            scale,
            bounds: s.bounds.map(|(a, b)| (down(a), down(b))),
            clear_below: s.clear_below.map(|x| x / scale),
            obstacles: s
                .obstacles
                .iter()
                .map(|o| Obstacle {
                    centre: down(o.centre),
                    half: down(o.half),
                    ball: o.ball,
                })
                .collect(),
            surfaces: s
                .surfaces
                .iter()
                .map(|x| Surface::new(down(x.origin), down(x.u), down(x.v)))
                .collect(),
            tint,
            skeleton: Skeleton::default(),
            fixes,
            max_depth,
            branch_sway: plant.value("branch_sway"),
        }
    }

    pub fn grow(mut self) -> (Skeleton, Vec<Fix>, f32, Crown) {
        let plant = self.plant;
        for layer in plant.layers.iter().filter(|x| x.on) {
            let li = self.index_of(layer);
            match layer.kind {
                LayerType::Trunk => self.grow_trunk(li),
                LayerType::Climber => crate::grow::climb::grow_climber(&mut self, li),
                LayerType::Root => {
                    let foot = self.foot();
                    self.place(li, &foot, 1.0);
                }
                _ => {}
            }
        }
        if let Some(clear) = self.clear_below {
            // clusters and blooms are kept by their middle, leaves by their base
            self.skeleton.sprites.retain(|s| match s.form {
                SpriteForm::Leaf { .. } => s.origin[1] >= clear && s.origin[1] + s.along[1] * s.length >= clear,
                _ => s.origin[1] - s.length * 0.5 >= clear,
            });
        }
        self.shade_sprites();
        (self.skeleton, self.fixes, self.scale, self.crown)
    }

    pub fn index_of(&self, layer: &LayerFile) -> usize {
        self.layers
            .iter()
            .position(|x| std::ptr::eq(*x, layer))
            .unwrap_or(0)
    }

    /// How far a layer `depth` deep has grown at the plant's age: trunk first, leaves last.
    pub fn growth(&self, depth: usize) -> f32 {
        let g = (self.age * (self.max_depth as f32 + 1.0) - depth as f32).clamp(0.0, 1.0);
        if depth == 0 { g.max(0.25) } else { g }
    }

    fn age_length(&self) -> f32 {
        0.3 + 0.7 * self.age
    }

    fn age_width(&self) -> f32 {
        0.2 + 0.8 * self.age
    }

    // a short upright stem at the root, for roots that grow from the ground
    fn foot(&self) -> Stem {
        let point = |t: f32| StemPoint {
            position: [0.0, self.ground(0.0, 0.0) + 0.05 * t, 0.0],
            direction: UP,
            side: [1.0, 0.0, 0.0],
            radius: 0.05,
            t,
            swing: 0.0,
            facing: None,
        };
        Stem {
            layer: 0,
            depth: 0,
            points: vec![point(0.0), point(1.0)],
            length: 0.05,
            key: Rng::new(&[self.seed, hash("foot")]).next(),
            broken: None,
            grounded: true,
            hold: Hold::default(),
        }
    }

    pub fn ground(&self, x: f32, z: f32) -> f32 {
        self.options
            .surroundings
            .ground_at(x * self.scale, z * self.scale)
            / self.scale
    }

    fn grow_trunk(&mut self, li: usize) {
        let layer = self.layers[li];
        let reseed = layer.number("reseed") as u64;
        let mut rng = Rng::new(&[self.seed, hash(&layer.id), reseed]);
        let stems = layer
            .value("stems")
            .varied(rng.signed(), false)
            .round()
            .clamp(1.0, 12.0) as usize;
        let spread = layer.value("spread").varied(rng.signed(), false);
        let length = layer.value("length").varied(rng.signed(), false) * self.age_length() * self.growth(0);
        // `width` is the thickness across, stems are kept by radius
        let width = layer.value("width").varied(rng.signed(), false) * 0.5 * self.age_width();
        let forks = layer.number("fork_levels") as usize;
        for s in 0..stems {
            let key = Rng::new(&[self.seed, hash(&layer.id), reseed, s as u64, 1]).next();
            let mut r = Rng::new(&[key, 3]);
            let turn = (s as f32 / stems as f32 * 360.0 + r.signed() * 25.0).to_radians();
            let out = [turn.cos(), 0.0, turn.sin()];
            let distance = if stems > 1 { spread * (0.5 + 0.5 * r.unit()) } else { 0.0 };
            let (x, z) = (out[0] * distance, out[2] * distance);
            let start = [x, self.ground(x, z), z];
            let lean = if stems > 1 { 0.3 } else { 0.0 };
            let dir = norm(add(add(UP, mul(out, lean)), mul([r.signed(), 0.0, r.signed()], 0.04)));
            let each = if stems > 1 { width / (stems as f32).sqrt() } else { width };
            let long = length * if stems > 1 { 1.0 + r.signed() * 0.12 } else { 1.0 };
            self.grow_stem(li, 0, start, dir, perpendicular(dir), long, each, 0.0, key, forks, 1.0, true, Hold { leans: true, ..Default::default() });
        }
    }

    /// Grows one stem of layer `li` and everything on it.
    #[allow(clippy::too_many_arguments)]
    pub fn grow_stem(&mut self, li: usize, depth: usize, start: V3, dir: V3, side: V3, length: f32, radius: f32, parent_t: f32, key: u64, forks_left: usize, share: f32, grounded: bool, hold: Hold) {
        if self.skeleton.stems.len() >= MAX_STEMS {
            if !self.fixes.iter().any(|x| x.what.contains("stems")) {
                self.fixes
                    .push(Fix::new("layers", format!("the plant reached {MAX_STEMS} stems; the rest were left out")));
            }
            return;
        }
        if !(length > 1e-3 && radius > 0.0 && length.is_finite()) {
            return;
        }
        let layer = self.layers[li];
        let mut rng = Rng::new(&[key, 11]);
        let fork_p = layer.value("fork_chance").at(rng.signed(), false, parent_t);
        let fork_roll = rng.unit();
        let fork_from = layer.number("fork_from").min(0.9);
        let fork_t = rng.range(fork_from, 0.9);
        let fork_angle = layer.value("fork_angle").varied(rng.signed(), true);
        let fork_turn = rng.unit() * 360.0;
        let break_p = layer
            .value("break_chance")
            .at(rng.signed(), false, parent_t)
            + if depth > 0 { (1.0 - self.health) * 0.25 } else { 0.0 };
        let break_roll = rng.unit();
        let break_at = layer
            .value("break_at")
            .varied(rng.signed(), false)
            .clamp(0.05, 1.0);
        let forks = forks_left > 0 && fork_roll < fork_p;
        let broken = depth > 0 && break_roll < break_p;
        let mut piece = if forks { fork_t } else { 1.0 };
        if broken {
            piece = piece.min(break_at);
        }
        let trace = Rng::new(&[key, 12]);
        let (mut points, exit) = self.trace(li, depth, start, dir, side, length * piece, radius, &mut trace.clone(), key);
        if let (Some(exit), true) = (exit, self.crown.how == "shorten") {
            piece *= exit.max(0.15);
            points = self
                .trace(li, depth, start, dir, side, length * piece, radius, &mut trace.clone(), key)
                .0;
        }
        if points.len() < 2 {
            return;
        }
        let mut hold = hold;
        if depth > 0 {
            hold.bough = hold.bough.or(Some(key));
        }
        let still = depth == 0 || layer.kind == LayerType::Root;
        for p in &mut points {
            // from nothing at its foot, so it never slides on what it grows on
            let own = if still { 0.0 } else { self.branch_sway.at(0.0, false, p.t) * p.t };
            p.swing = (hold.swing + own).min(1.0);
        }
        let stem = Stem {
            layer: li,
            depth,
            length: length * piece,
            key,
            broken: broken.then(|| layer.number("break_rough")),
            grounded,
            points,
            hold,
        };
        let tip = *stem.points.last().unwrap();
        self.skeleton.points.push(MarkedPoint {
            layer: layer.id.clone(),
            kind: "tip".to_string(),
            position: tip.position,
            direction: tip.direction,
        });
        let tip_hold = stem.hold_at(&tip);
        self.skeleton.stems.push(stem);
        let index = self.skeleton.stems.len() - 1;
        if layer.kind == LayerType::Frond {
            self.frond_leaves(index);
        }
        if forks && !broken && piece >= fork_t * 0.999 {
            let axis = norm_or(cross(tip.direction, rotate(tip.side, tip.direction, fork_turn)), perpendicular(tip.direction));
            for (n, sign) in [(0u64, 1.0f32), (1, -1.0)] {
                let d = rotate(tip.direction, axis, sign * fork_angle * 0.5);
                let child_key = Rng::new(&[key, 13, n]).next();
                let width = tip.radius.max(radius * 0.1) * 0.9;
                self.grow_stem(
                    li,
                    depth,
                    tip.position,
                    d,
                    norm_or(flatten(tip.side, d), perpendicular(d)),
                    length * (1.0 - fork_t),
                    width,
                    parent_t,
                    child_key,
                    forks_left - 1,
                    share * (1.0 - fork_t),
                    grounded,
                    tip_hold,
                );
            }
        }
        self.grow_children(index, share * piece);
    }

    /// The cuts of a stem, and how far along it first left the crown when it did.
    #[allow(clippy::too_many_arguments)]
    fn trace(&self, li: usize, depth: usize, start: V3, dir: V3, side: V3, length: f32, radius: f32, rng: &mut Rng, key: u64) -> (Vec<StemPoint>, Option<f32>) {
        let layer = self.layers[li];
        let kind = layer.kind;
        let n = layer.number("segments").max(1.0) as usize;
        let step = length / n as f32;
        let values = ["taper", "bend", "gravity", "to_light", "wander", "twist", "sink"].map(|x| (layer.value(x), rng.signed()));
        let [taper, bend, gravity, to_light, wander, twist, sink] = values;
        let wander_size = layer.number("wander_size").max(0.01);
        let kink = layer.value("kink");
        let arch = layer.value("arch").varied(rng.signed(), false);
        let hug = layer.number("hug_ground");
        let crowned = self.crown.is_on() && depth > 0 && kind != LayerType::Root;
        let margin = 1.0 + (1.0 - self.crown.strength) * 0.6;
        let (mut pos, mut dir, mut side) = (start, norm(dir), norm_or(flatten(side, norm(dir)), perpendicular(norm(dir))));
        let mut points = vec![];
        let mut exit = None;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let r = (radius * taper.0.at(taper.1, false, t)).max(radius * 0.02);
            points.push(StemPoint {
                position: pos,
                direction: dir,
                side,
                radius: r,
                t,
                swing: 0.0,
                facing: None,
            });
            if i == n {
                break;
            }
            let bend_by = bend.0.at(bend.1, true, t) / n as f32;
            dir = rotate(dir, side, bend_by);
            dir = norm(add(dir, mul(DOWN, gravity.0.at(gravity.1, false, t) * 1.5 / n as f32)));
            dir = norm(add(dir, mul(self.sun, to_light.0.at(to_light.1, false, t) * 1.5 / n as f32)));
            let stray = noise3(mul(pos, 1.0 / wander_size), key);
            dir = norm(add(dir, mul(stray, wander.0.at(wander.1, false, t) * (step / wander_size).min(1.0) * 1.2)));
            let kink_by = kink.varied(rng.signed(), true);
            let kink_axis = rotate(perpendicular(dir), dir, rng.unit() * 360.0);
            dir = rotate(dir, kink_axis, kink_by);
            if kind == LayerType::Root {
                dir = norm(lerp(dir, norm_or(flatten(dir, UP), dir), hug));
            }
            if crowned && self.crown.how == "bend" && self.crown.excess(pos) > 1.0 {
                let [ax, az] = self.crown.axis(pos[1]);
                dir = norm(lerp(dir, norm_or([ax - pos[0], 0.0, az - pos[2]], dir), self.crown.strength * 0.6));
            }
            let mut next = add(pos, mul(dir, step));
            let mut stop = false;
            for o in &self.obstacles {
                if o.contains(next, r) {
                    dir = norm(add(dir, mul(norm(sub(next, o.centre)), 1.5)));
                    next = add(pos, mul(dir, step));
                    stop |= o.contains(next, r);
                }
            }
            if let Some((lo, hi)) = self.bounds
                && !inside(next, lo, hi, r)
            {
                for a in 0..3 {
                    if next[a] < lo[a] + r || next[a] > hi[a] - r {
                        dir[a] = 0.0;
                    }
                }
                dir = norm_or(dir, mul(sub(pos, next), 1.0));
                next = add(pos, mul(dir, step));
                stop |= !inside(next, lo, hi, r);
            }
            if let (Some(clear), true) = (self.clear_below, depth > 0 && kind != LayerType::Root)
                && next[1] < clear
            {
                dir[1] = dir[1].max(0.3);
                dir = norm(dir);
                next = add(pos, mul(dir, step));
                stop |= next[1] < clear;
            }
            if stop {
                break;
            }
            side = norm_or(flatten(rotate(side, dir, twist.0.at(twist.1, true, t) * step), dir), perpendicular(dir));
            pos = next;
            if kind == LayerType::Root {
                let ground = self.ground(pos[0], pos[2]);
                let target = ground - sink.0.at(sink.1, false, t) * r + arch * (std::f32::consts::PI * t).sin();
                pos[1] += (target - pos[1]) * hug;
            }
            if crowned {
                let e = self.crown.excess(pos);
                if self.crown.how == "cut" && e > 1.0 {
                    points.push(StemPoint {
                        position: pos,
                        direction: dir,
                        side,
                        radius: r,
                        t: (i + 1) as f32 / n as f32,
                        swing: 0.0,
                        facing: None,
                    });
                    break;
                }
                if exit.is_none() && e > margin {
                    exit = Some(i as f32 / n as f32);
                }
            }
        }
        (points, exit)
    }

    pub fn grow_children(&mut self, stem: usize, share: f32) {
        let stem = self.skeleton.stems[stem].clone();
        let layer = self.layers[stem.layer];
        for child in layer.layers.iter().filter(|x| x.on) {
            let ci = self.index_of(child);
            if self.growth(self.depths[ci]) > 0.0 {
                self.place(ci, &stem, share);
            }
        }
    }

    /// Sets the layer `li` along `stem`, as many as its count and chance say.
    pub fn place(&mut self, li: usize, stem: &Stem, share: f32) {
        let layer = self.layers[li];
        let depth = stem.depth + 1;
        let reseed = layer.number("reseed") as u64;
        let id = hash(&layer.id);
        let mut rng = Rng::new(&[stem.key, id, reseed]);
        let count = layer.value("count");
        let mut n = count.varied(rng.signed(), false);
        if layer.text("count_by") == "per_metre" {
            n *= stem.length;
        }
        let n = (n * share).round().clamp(0.0, 2000.0) as usize;
        let (mut from, mut to) = (layer.number("from"), layer.number("to"));
        if from > to {
            std::mem::swap(&mut from, &mut to);
        }
        let arrange = layer.text("arrange");
        let per = (layer.number("per_whorl") as usize).max(1);
        let roll = layer.value("roll");
        let side = layer.number("side");
        let chance = layer.value("chance");
        let at_tip = layer.toggle("at_tip");
        let groups = |size: usize| n.div_ceil(size).max(1) as f32;
        for k in 0..n + at_tip as usize {
            let mut r = Rng::new(&[stem.key, id, reseed, k as u64 + 7]);
            let tip = k == n;
            let t = if tip {
                1.0
            } else {
                let even = |g: usize, of: f32| from + (to - from) * (g as f32 + 0.5) / of;
                match arrange.as_str() {
                    "random" => r.range(from, to),
                    "whorl" => even(k / per, groups(per)),
                    "opposite" => even(k / 2, groups(2)),
                    _ => even(k, n as f32),
                }
            };
            let turn = match arrange.as_str() {
                "alternate" => k as f32 * 180.0,
                "opposite" => (k / 2) as f32 * 90.0 + (k % 2) as f32 * 180.0,
                "whorl" => (k % per) as f32 * 360.0 / per as f32 + (k / per) as f32 * roll.value,
                "random" => r.unit() * 360.0,
                _ => k as f32 * roll.value,
            } + roll.vary * r.signed();
            let p = chance.at(r.signed(), false, t) * count.along.at(t);
            if !tip && r.unit() >= p {
                continue;
            }
            let point = stem.at(t);
            let mut around = rotate(point.side, point.direction, turn);
            if side != 0.0 {
                let up = norm_or(flatten(mul(UP, side.signum()), point.direction), around);
                around = norm(lerp(around, up, side.abs()));
            }
            if tip {
                around = point.direction;
            }
            if let Some(clear) = self.clear_below
                && point.position[1] < clear
                && layer.kind != LayerType::Root
            {
                continue;
            }
            if self.crown.is_on() && stem.depth == 0 && layer.kind == LayerType::Branch && point.position[1] < self.crown.base * self.crown.strength {
                continue;
            }
            let key = r.next();
            self.attach(li, depth, stem, point, around, t, key, &mut r);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn attach(&mut self, li: usize, depth: usize, stem: &Stem, point: StemPoint, around: V3, t: f32, key: u64, r: &mut Rng) {
        let layer = self.layers[li];
        let tilt = |angle: f32| {
            let axis = norm_or(cross(point.direction, around), perpendicular(point.direction));
            if dot(around, point.direction) > 0.999 { point.direction } else { rotate(point.direction, axis, angle) }
        };
        match layer.kind {
            LayerType::Branch | LayerType::Root | LayerType::Frond => {
                let angle = layer.value("angle").at(r.signed(), true, t);
                let mut length = layer.value("length").at(r.signed(), false, t);
                if layer.text("length_by") == "parent" {
                    length *= stem.length;
                }
                length *= self.growth(depth) * self.age_length();
                let width = (layer.value("width").at(r.signed(), false, t) * 0.5 * self.age_width()).min(point.radius * 0.9);
                let mut dir = tilt(angle);
                if layer.kind == LayerType::Root {
                    dir = norm_or(add(flatten(dir, UP), mul(DOWN, 0.15)), around);
                }
                let side = norm_or(flatten(point.direction, dir), perpendicular(dir));
                let forks = layer.number("fork_levels") as usize;
                let start = add(point.position, mul(dir, point.radius * 0.3));
                let mut hold = stem.hold_at(&point);
                hold.leans &= layer.kind != LayerType::Root;
                self.grow_stem(li, depth, start, dir, side, length, width, t, key, forks, 1.0, stem.grounded && layer.kind == LayerType::Root, hold);
            }
            LayerType::Mesh => {
                let angle = layer.value("angle").at(r.signed(), true, t);
                let scale = layer.value("model_scale").varied(r.signed(), false);
                let dir = norm(lerp(tilt(angle), DOWN, layer.number("upright")));
                let across = norm_or(cross(dir, around), perpendicular(dir));
                let normal = cross(across, dir);
                self.skeleton.models.push(ModelPlacement {
                    layer: layer.id.clone(),
                    model: layer.text("model"),
                    position: add(point.position, mul(around, point.radius)),
                    axes: [mul(across, scale), mul(dir, scale), mul(normal, scale)],
                });
            }
            LayerType::Leaf | LayerType::Cluster | LayerType::Bloom => self.attach_sprite(li, depth, point, around, t, key, r, tilt, stem.hold_at(&point)),
            LayerType::Trunk | LayerType::Climber => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn attach_sprite(&mut self, li: usize, depth: usize, point: StemPoint, around: V3, t: f32, key: u64, r: &mut Rng, tilt: impl Fn(f32) -> V3, hold: Hold) {
        if self.skeleton.sprites.len() >= MAX_SPRITES {
            if !self.fixes.iter().any(|x| x.what.contains("leaves")) {
                self.fixes
                    .push(Fix::new("layers", format!("the plant reached {MAX_SPRITES} leaves; the rest were left out")));
            }
            return;
        }
        let layer = self.layers[li];
        let keep_roll = r.unit();
        let angle = layer.value("angle").at(r.signed(), true, t);
        let size = layer.value("size").at(r.signed(), false, t) * (0.5 + 0.5 * self.age);
        let droop = layer
            .value("droop")
            .varied(r.signed(), false)
            .clamp(0.0, 1.0);
        let to_light = layer
            .value("to_light")
            .varied(r.signed(), false)
            .clamp(0.0, 1.0);
        let pick = r.next();
        let wide = layer.value("wide").varied(r.signed(), false).max(0.02);
        let stalk = layer.value("stalk").varied(r.signed(), false).max(0.0);
        let fold = layer.value("fold").varied(r.signed(), false);
        let curl = layer.value("curl").varied(r.signed(), false);
        let bulge = layer.value("bulge").varied(r.signed(), false);
        let leafy = layer.kind != LayerType::Bloom;
        let keep = if leafy { self.leafiness * (0.35 + 0.65 * self.health) } else { self.health.max(0.2) };
        if keep_roll >= keep || size <= 0.0 {
            return;
        }
        let up = layer.number("upright");
        let mut dir = norm(lerp(tilt(angle), DOWN, droop));
        if layer.kind == LayerType::Bloom {
            dir = norm(lerp(dir, DOWN, up));
        }
        let light = point
            .facing
            .unwrap_or_else(|| self.light_at(point.position));
        let flat = norm_or(flatten(cross(dir, point.direction), dir), perpendicular(dir));
        let lit = norm_or(flatten(light, dir), flat);
        let flat = if dot(flat, lit) < 0.0 { mul(flat, -1.0) } else { flat };
        let normal = norm(lerp(flat, lit, to_light));
        let across = norm(cross(normal, dir));
        let base = add(point.position, mul(around, point.radius));
        let (form, length, width, origin, colours) = match layer.kind {
            LayerType::Leaf => {
                let form = SpriteForm::Leaf {
                    outline: layer.text("outline"),
                    widest: layer.number("widest"),
                    fold,
                    curl,
                };
                (form, size, size * wide, add(base, mul(dir, stalk)), self.leaf_colours(pick))
            }
            LayerType::Cluster => {
                let form = SpriteForm::Cluster {
                    form: layer.text("form"),
                    cards: layer.number("cards") as usize,
                    bulge,
                    trim: layer.number("trim"),
                    picture: layer.text("picture"),
                    leaves: layer.number("leaves") as usize,
                    contrast: layer.number("contrast"),
                    pixels: layer.number("pixels") as usize,
                };
                (form, size, size, add(base, mul(dir, size * 0.35)), self.leaf_colours(pick))
            }
            _ => {
                let pairs = match layer.get("colours") {
                    Setting::Pairs(x) if !x.is_empty() => x,
                    _ => vec![[Colour::new(1.0, 1.0, 1.0); 2]],
                };
                let heart = match layer.get("heart") {
                    Setting::Pair(x) => x,
                    _ => [Colour::new(0.9, 0.75, 0.25); 2],
                };
                let colours = pairs[(pick % pairs.len() as u64) as usize].map(|c| c.dry((1.0 - self.health) * 0.6));
                let form = SpriteForm::Bloom {
                    form: layer.text("form"),
                    petals: layer.number("petals") as usize,
                    petal_wide: layer.number("petal_wide"),
                    cup: layer.number("cup"),
                    heart,
                };
                (form, size, size, add(base, mul(dir, size * 0.3)), colours)
            }
        };
        self.skeleton.sprites.push(Sprite {
            layer: li,
            form,
            origin,
            along: dir,
            across,
            normal,
            length,
            width,
            colours,
            shade: 1.0,
            outward: normal,
            two_sided: layer.toggle("two_sided"),
            key,
            depth,
            hold,
        });
    }

    /// Where light comes from at `p`: the nearest lamp in reach, else the sun.
    pub fn light_at(&self, p: V3) -> V3 {
        let world = mul(p, self.scale);
        let lamp = self
            .options
            .surroundings
            .lamps
            .iter()
            .filter(|l| len(sub(l.position, world)) < l.reach)
            .min_by(|a, b| len(sub(a.position, world)).total_cmp(&len(sub(b.position, world))));
        match lamp {
            Some(l) => norm_or(sub(l.position, world), self.sun),
            None => self.sun,
        }
    }

    /// A leaf's base and tip colours from pair `pick`, in its season, health and tint.
    pub fn leaf_colours(&self, pick: u64) -> [Colour; 2] {
        let pairs = |name: &str| match self.plant.get(name) {
            Setting::Pairs(x) if !x.is_empty() => x,
            _ => vec![[Colour::new(0.2, 0.4, 0.15), Colour::new(0.35, 0.55, 0.2)]],
        };
        let (first, second) = (pairs("leaf.colours"), pairs("leaf.season_colours"));
        let a = first[(pick % first.len() as u64) as usize];
        let b = second[(pick % second.len() as u64) as usize];
        [0, 1].map(|i| {
            let mut c = a[i].mix(b[i], self.season).dry((1.0 - self.health) * 0.6);
            if let Some((tint, by)) = self.tint {
                c = c.mix(tint, by);
            }
            c
        })
    }

    fn frond_leaves(&mut self, index: usize) {
        let stem = self.skeleton.stems[index].clone();
        let layer = self.layers[stem.layer];
        let mut r = Rng::new(&[stem.key, 21]);
        let colours = self.leaf_colours(r.next());
        let two_sided = layer.toggle("two_sided");
        let up = |p: &StemPoint| norm_or(flatten(UP, p.direction), p.side);
        if layer.text("blade") == "whole" {
            let width = layer.value("blade_width");
            let wr = r.signed();
            let points = stem
                .points
                .iter()
                .map(|p| (p.position, norm_or(cross(p.direction, up(p)), p.side), width.at(wr, false, p.t) * 0.5 * (1.0 - p.t.powi(6)), p.t, p.swing))
                .collect();
            let tears = (0..(layer.number("split") * 14.0).round() as usize)
                .map(|_| r.range(0.1, 0.95))
                .collect();
            self.skeleton.ribbons.push(Ribbon {
                layer: stem.layer,
                points,
                tears,
                colours,
                two_sided,
                key: stem.key,
                hold: stem.hold,
            });
            return;
        }
        let pairs = layer.number("leaflets").max(1.0) as usize;
        let size = layer.value("leaflet_size");
        let wide = layer.number("leaflet_wide");
        for i in 0..pairs {
            let t = 0.08 + 0.9 * (i as f32 + 0.5) / pairs as f32;
            let p = stem.at(t);
            let length = size.at(r.signed(), false, t);
            for sign in [-1.0f32, 1.0] {
                let key = r.next();
                let out = mul(norm_or(cross(p.direction, up(&p)), p.side), sign);
                let along = norm(add(lerp(p.direction, out, 0.8), mul(DOWN, 0.15)));
                let normal = norm_or(flatten(up(&p), along), UP);
                let across = norm(cross(normal, along));
                let form = SpriteForm::Leaf {
                    outline: "spear".to_string(),
                    widest: 0.4,
                    fold: 0.1,
                    curl: 0.0,
                };
                let sprite = Sprite {
                    layer: stem.layer,
                    form,
                    origin: p.position,
                    along,
                    across,
                    normal,
                    length,
                    width: length * wide,
                    colours,
                    shade: 1.0,
                    outward: normal,
                    two_sided,
                    key,
                    depth: stem.depth + 1,
                    hold: stem.hold_at(&p),
                };
                self.skeleton.sprites.push(sprite);
            }
        }
    }

    /// Leaves inside the crown are darker, those on top paler; the hollow middle and the gaps are left out.
    fn shade_sprites(&mut self) {
        let leafy: Vec<usize> = (0..self.skeleton.sprites.len())
            .filter(|&i| !matches!(self.skeleton.sprites[i].form, SpriteForm::Bloom { .. }))
            .collect();
        if leafy.is_empty() {
            return;
        }
        let plant = self.plant;
        let (centre, radii) = if self.crown.is_on() {
            (self.crown.centre(), [self.crown.width * 0.5, self.crown.height * 0.5, self.crown.width * 0.5])
        } else {
            self.middle_and_reach(&leafy)
        };
        let (hollow, gaps) = (self.crown.hollow, self.crown.gaps);
        let gap_size = radii.iter().cloned().fold(0.0, f32::max) * 0.45;
        let kept: Vec<usize> = leafy
            .iter()
            .copied()
            .filter(|&i| {
                let s = &self.skeleton.sprites[i];
                let n = noise(mul(s.origin, 1.0 / gap_size.max(0.05)), self.seed ^ 0x6a9) * 0.5 + 0.5;
                !((share_out(sub(s.origin, centre), radii) < hollow * 0.85 && s.depth > 1) || n < gaps * 0.7)
            })
            .collect();
        // a plant whose leaves would all go keeps them
        let kept = if kept.is_empty() { leafy.clone() } else { kept };

        // light goes by the leaves that are left, as they may stop far short of the outline
        let (centre, radii) = self.middle_and_reach(&kept);
        // a climber lies on its wall and has no inside
        if plant.layers.iter().all(|x| x.kind != LayerType::Climber) {
            self.skeleton.crown = Some((centre, radii));
        }
        let (dark, top, vary) = (plant.number("leaf.inside_dark"), plant.number("leaf.top_light"), plant.number("leaf.vary"));
        let mut gone = vec![false; self.skeleton.sprites.len()];
        for &i in &leafy {
            gone[i] = true;
        }
        for &i in &kept {
            gone[i] = false;
            let s = &mut self.skeleton.sprites[i];
            let d = sub(s.origin, centre);
            let inside = share_out(d, radii);
            let height = (d[1] / radii[1] * 0.5 + 0.5).clamp(0.0, 1.0);
            let mut r = Rng::new(&[s.key, 31]);
            s.shade = (1.0 - dark * (1.0 - inside.min(1.0))) * (1.0 + top * height) * (1.0 + vary * r.signed());
            s.outward = norm_or(d, s.normal);
        }
        let mut i = 0;
        self.skeleton.sprites.retain(|_| {
            i += 1;
            !gone[i - 1]
        });
    }

    // the middle of these sprites and how far they reach from it each way
    fn middle_and_reach(&self, sprites: &[usize]) -> (V3, V3) {
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for &i in sprites {
            let p = self.skeleton.sprites[i].origin;
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        (mul(add(lo, hi), 0.5), [0, 1, 2].map(|a| ((hi[a] - lo[a]) * 0.5).max(0.05)))
    }
}

// how far out `d` is from the middle of a ball that reaches `radii`: 1 at its edge
fn share_out(d: V3, radii: V3) -> f32 {
    (0..3)
        .map(|a| (d[a] / radii[a]).powi(2))
        .sum::<f32>()
        .sqrt()
}

fn inside(p: V3, lo: V3, hi: V3, margin: f32) -> bool {
    (0..3).all(|a| p[a] >= lo[a] + margin.min((hi[a] - lo[a]) * 0.5) && p[a] <= hi[a] - margin.min((hi[a] - lo[a]) * 0.5))
}
