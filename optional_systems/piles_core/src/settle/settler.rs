use crate::settle::footprint::Footprint;
use crate::settle::heap_core::HeapCore;
use crate::settle::height_grid::{CORE, GROUND, HeightGrid};
use crate::settle::seat::Seat;
use crate::settle::turning::{axis_order, rest_axes, tilted};
use crate::shape::make::make;
use crate::shape::rolls::Rolls;
use crate::shape::solid::Solid;
use crate::{HeapShape, Hold, LeftOut, ModelMesh, PieceFile, PileFile, ShapeType, Surroundings, Why};
use design_core::maths::{V3, add, dot, mul, norm_or, rotate};
use design_core::rng::{Rng, hash};

const TRIES: u64 = 12;
const SLIDES: usize = 6;

/// Puts a pile's pieces down one at a time, in list order, by rules and not by physics.
pub struct Settler<'a> {
    pub pile: &'a PileFile,
    pub heap: HeapShape,
    pub surroundings: &'a Surroundings,
    pub models: &'a [(String, ModelMesh)],
    pub seed: u64,
    pub scale: f32,
    pub grid: HeightGrid,
    pub core: Option<HeapCore>,
    pub seats: Vec<Seat>,
    pub left_out: Vec<LeftOut>,
}

impl<'a> Settler<'a> {
    pub fn new(pile: &'a PileFile, surroundings: &'a Surroundings, models: &'a [(String, ModelMesh)], seed: u64, scale: f32) -> Settler<'a> {
        let heap = HeapShape::new(pile, scale, seed);
        let (mut least, mut most, mut furthest) = (f32::MAX, 0.0f32, 1.0f32);
        for piece in pile.pieces.iter().filter(|x| x.on) {
            let size = piece.value("size");
            let curve = size
                .along
                .points
                .iter()
                .map(|p| p[1])
                .fold([1.0f32, 1.0], |x, y| [x[0].min(y), x[1].max(y)]);
            let shares = ["tall", "wide"].map(|x| {
                let v = piece.value(x);
                v.value * (1.0 + v.vary)
            });
            let longest = size.value * (1.0 + size.vary) * curve[1] * shares[0].max(shares[1]).max(1.0);
            // a thin piece needs a column under every part of it
            let thin = match piece.shape {
                ShapeType::Rod => shares[0].min(shares[1]) * 2.5,
                _ => 1.0f32,
            };
            least = least.min(size.value * scale * (1.0 - size.vary * 0.5) * curve[0].max(0.2) * thin.min(1.0));
            most = most.max(longest * scale);
            furthest = furthest.max(piece.number("to")).max(piece.number("from"));
        }
        // room to slide outward, but none beyond the walls of its room
        let mut half = heap.reach(furthest).map(|x| x + most * 1.5);
        if let Some((lo, hi)) = surroundings.bounds {
            for (k, axis) in [(0, 0), (1, 2)] {
                half[k] = half[k].min(lo[axis].abs().max(hi[axis].abs()) + most * 0.5);
            }
        }
        // fine enough for the small pieces, coarse enough that a large one or a wide pile stays quick
        let cell = (least * 0.2)
            .max(half[0].max(half[1]) / 160.0)
            .max(most / 36.0)
            .clamp(1e-4, 10.0);
        let mut grid = HeightGrid::new(half, cell, |x, z| surroundings.ground_at(x, z));
        let core = heap
            .core
            .then(|| HeapCore::new(&heap, surroundings))
            .filter(|x| !x.solid.faces.is_empty());
        if let Some(core) = &core {
            grid.add_core(
                core.solid
                    .faces
                    .iter()
                    .map(|f| f.corners.map(|c| core.solid.points[c as usize])),
            );
        }
        Settler {
            pile,
            heap,
            surroundings,
            models,
            seed,
            scale,
            grid,
            core,
            seats: vec![],
            left_out: vec![],
        }
    }

    /// Puts down every piece of every kind.
    pub fn settle(&mut self) {
        for (index, piece) in self.pile.pieces.iter().enumerate() {
            if !piece.on {
                continue;
            }
            let key = Rng::new(&[self.seed, hash(&piece.id), piece.number("reseed") as u64]).next();
            let whole = Rolls { key, out: 0.0, still: false };
            if whole.rng("chance").unit() >= piece.number("chance") {
                continue;
            }
            let count = piece
                .value("count")
                .varied(whole.rng("count").signed(), false)
                .round()
                .clamp(0.0, 500.0) as u64;
            let mut stopped = [0usize; 4];
            for n in 0..count {
                if let Err(why) = self.put_down(index, piece, Rng::new(&[key, n]).next()) {
                    stopped[why as usize] += 1;
                }
            }
            let count = stopped.iter().sum();
            if count > 0 {
                let most = (0..4).rev().max_by_key(|x| stopped[*x]).unwrap_or(0);
                self.left_out
                    .push(LeftOut { piece: piece.id.clone(), count, why: Why::ALL[most] });
            }
        }
    }

    /// Stands one of `piece` by itself on the ground, unturned and of its plain size.
    pub fn stand_alone(&mut self, index: usize) {
        let Some(piece) = self.pile.pieces.get(index) else { return };
        let rolls = Rolls {
            key: Rng::new(&[self.seed, hash(&piece.id)]).next(),
            out: 0.0,
            still: true,
        };
        let size = piece.value("size").value * self.scale;
        let (solid, model) = make(piece, &rolls, 1.0, self.models);
        let (lo, hi) = solid.bounds();
        // over its own origin, so moving one part does not move the rest
        let over = [0, 2].map(|i| solid.offset[i] * solid.scale[i] * size);
        let middle = [over[0], self.surroundings.ground_at(0.0, 0.0) - lo[1] * size, over[1]];
        self.seats.push(Seat {
            piece: index,
            rolls,
            size,
            middle,
            axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            solid,
            low: add(middle, mul(lo, size)),
            high: add(middle, mul(hi, size)),
            model,
            holds: vec![Hold::Ground],
            touching: 1.0,
        });
    }

    fn put_down(&mut self, index: usize, piece: &PieceFile, key: u64) -> Result<(), Why> {
        let mut stopped = [0usize; 4];
        for n in 0..TRIES {
            let mut rng = Rng::new(&[key, n, 0x9e]);
            let out = self.pick_out(piece, &mut rng);
            let rolls = Rolls { key, out, still: false };
            let size = rolls.value(piece, "size") * self.scale;
            let (solid, model) = make(piece, &rolls, 1.0, self.models);
            if solid.faces.is_empty() {
                return Err(Why::NothingHolds);
            }
            let stand = piece.text("rest");
            let at = self.pick_place(index, &stand, out, &mut rng);
            let result = match stand.as_str() {
                "leaning" => self
                    .lean(piece, &rolls, &solid, size, at, &mut rng)
                    .or_else(|_| self.lay(piece, "flat", &rolls, &solid, size, at, &mut rng)),
                _ => self.lay(piece, &stand, &rolls, &solid, size, at, &mut rng),
            };
            match result {
                Ok((footprint, axes, column, y, holds, touching)) => {
                    let [x, z] = self.grid.at(column);
                    let number = self.seats.len();
                    self.grid.add(&footprint, column, y, number as u32);
                    // a piece moved onto a column by its lowest point has its middle moved with it
                    let raw = mul(turn(&axes, solid.points[0]), size);
                    let moved = [footprint.points[0][0] - raw[0], 0.0, footprint.points[0][2] - raw[2]];
                    let at = [x, y, z];
                    self.seats.push(Seat {
                        piece: index,
                        rolls,
                        size,
                        middle: add(at, moved),
                        axes,
                        solid,
                        low: add(at, footprint.low),
                        high: add(at, footprint.high),
                        model,
                        holds,
                        touching,
                    });
                    return Ok(());
                }
                Err(why) => stopped[why as usize] += 1,
            }
        }
        let most = (0..4).rev().max_by_key(|x| stopped[*x]).unwrap_or(0);
        Err(Why::ALL[most])
    }

    // how far from the middle, by `from`, `to`, `bunch` and the curve on `count`
    fn pick_out(&self, piece: &PieceFile, rng: &mut Rng) -> f32 {
        let (a, b) = (piece.number("from"), piece.number("to"));
        let (from, to) = (a.min(b), a.max(b));
        let bunch = piece.number("bunch");
        let curve = piece.value("count").along;
        let top = curve.points.iter().map(|p| p[1]).fold(0.0, f32::max);
        let mut out = from;
        for _ in 0..16 {
            let x = rng.unit();
            let x = if bunch >= 0.0 { x.powf(1.0 + 4.0 * bunch) } else { 1.0 - (1.0 - x).powf(1.0 - 4.0 * bunch) };
            // even over the ground, of which a round pile has more further out
            out = if self.heap.is_banked() { from + (to - from) * x } else { (from * from + (to * to - from * from) * x).sqrt() };
            if curve.points.is_empty() || top <= 0.0 || rng.unit() * top <= curve.at(out) {
                break;
            }
        }
        out
    }

    // of a few places that far out, the one with the most room under the heap's profile
    fn pick_place(&self, index: usize, stand: &str, out: f32, rng: &mut Rng) -> [f32; 2] {
        let mut best = ([0.0; 2], f32::MIN);
        for _ in 0..3 {
            let at = self
                .heap
                .place(out, rng.unit(), if rng.chance(0.5) { 1.0 } else { -1.0 });
            let room = self.surroundings.ground_at(at[0], at[1]) + self.heap.limit(at) - self.grid.top_at(at[0], at[1]);
            if room > best.1 {
                best = (at, room);
            }
        }
        if stand == "stacked" && self.heap.height > 0.0 && rng.chance(0.8) {
            let stacks: Vec<[f32; 2]> = self
                .seats
                .iter()
                .filter(|x| x.piece == index)
                .map(|x| [x.middle[0], x.middle[2]])
                .filter(|at| self.surroundings.ground_at(at[0], at[1]) + self.heap.limit(*at) > self.grid.top_at(at[0], at[1]))
                .collect();
            if !stacks.is_empty() {
                return stacks[rng.pick(stacks.len())];
            }
        }
        best.0
    }

    // the level way its long side points
    fn facing(&self, piece: &PieceFile, at: [f32; 2], stray: f32, rng: &mut Rng) -> V3 {
        let any = rng.unit() * 360.0;
        let out = self.heap.outward(at);
        let way = match piece.text("face").as_str() {
            "out" => out,
            "around" => [-out[2], 0.0, out[0]],
            "along" => [1.0, 0.0, 0.0],
            _ => return rotate([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], any),
        };
        rotate(way, [0.0, 1.0, 0.0], stray * rng.signed())
    }

    #[allow(clippy::too_many_arguments)]
    fn lay(&self, piece: &PieceFile, stand: &str, rolls: &Rolls, solid: &Solid, size: f32, at: [f32; 2], rng: &mut Rng) -> Result<Rested, Why> {
        let tilt = rolls.value(piece, "tilt");
        let mut at = at;
        let mut way = self.facing(piece, at, tilt, rng);
        let order = axis_order(solid);
        let (lo, hi) = solid.bounds();
        let up = match stand {
            "upright" => order[0],
            // heavy on its broad sides, but any of them
            "tumbled" => {
                let areas = [0, 1, 2].map(|i| {
                    let side = (hi[(i + 1) % 3] - lo[(i + 1) % 3]) * (hi[(i + 2) % 3] - lo[(i + 2) % 3]);
                    side * side
                });
                let mut x = rng.unit() * (areas[0] + areas[1] + areas[2]);
                (0..3)
                    .find(|i| {
                        x -= areas[*i];
                        x < 0.0
                    })
                    .unwrap_or(1)
            }
            _ => order[2],
        };
        let over = stand == "tumbled" && rng.chance(0.5);
        // what it lies on tips it, as far as a third of the way over
        let r = size * 0.35;
        let under = |x: f32, z: f32| if self.heap.height > 0.0 { self.grid.top_at(x, z) } else { self.surroundings.ground_at(x, z) };
        let slope = |x: f32, z: f32| (under(x, z) - under(-x + at[0] * 2.0, -z + at[1] * 2.0)) / (2.0 * r);
        let mut normal = norm_or([-slope(at[0] + r, at[1]).clamp(-0.8, 0.8), 1.0, -slope(at[0], at[1] + r).clamp(-0.8, 0.8)], [0.0, 1.0, 0.0]);
        let mut lean = tilt;
        match stand {
            "upright" => normal = [0.0, 1.0, 0.0],
            "stacked" => {
                lean = 0.0;
                if let Some(under) = self
                    .seats
                    .get(self.grid.by_at(at[0], at[1]) as usize)
                    .filter(|x| x.piece < self.pile.pieces.len())
                {
                    let level: Vec<V3> = under
                        .axes
                        .iter()
                        .copied()
                        .filter(|x| x[1].abs() < 0.6)
                        .collect();
                    let spans = axis_order(&under.solid);
                    let long = under.axes[spans[0]];
                    let along = if long[1].abs() < 0.6 { long } else { level.first().copied().unwrap_or([1.0, 0.0, 0.0]) };
                    way = rotate(norm_or([along[0], 0.0, along[2]], [1.0, 0.0, 0.0]), [0.0, 1.0, 0.0], tilt * rng.signed());
                    let stray = size * 0.003 * tilt;
                    at = [under.middle[0] + stray * rng.signed(), under.middle[2] + stray * rng.signed()];
                    if let Some(flattest) = under.axes.iter().copied().find(|x| x[1].abs() > 0.8) {
                        normal = if flattest[1] < 0.0 { mul(flattest, -1.0) } else { flattest };
                    }
                }
            }
            _ => {}
        }
        let mut axes = rest_axes(up, over, way, order);
        if lean > 0.0 {
            let round = rotate([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], rng.unit() * 360.0);
            axes = axes.map(|x| rotate(x, round, lean));
        }
        let axes = tilted(axes, normal);
        let footprint = self.footprint(solid, &axes, size);
        let sink = rolls.value(piece, "sink");
        let (column, y, holds, touching) = self.seat(&footprint, at, sink, piece.number("overlap"))?;
        Ok((footprint, axes, column, y, holds, touching))
    }

    fn footprint(&self, solid: &Solid, axes: &[V3; 3], size: f32) -> Footprint {
        let points = solid
            .points
            .iter()
            .map(|p| mul(turn(axes, *p), size))
            .collect();
        Footprint::new(points, solid.faces.iter().map(|f| f.corners), self.grid.cell, &self.surroundings.walls)
    }

    // lowers it at `at`, and moves it off what does not hold it until something does
    fn seat(&self, piece: &Footprint, at: [f32; 2], sink: f32, overlap: f32) -> Result<([i32; 2], f32, Vec<Hold>, f32), Why> {
        let mut column = self.grid.column(at[0], at[1]);
        let height = piece.height();
        for _ in 0..=SLIDES {
            column = self.keep_in(piece, column)?;
            let (touch, bare) = self.grid.drop(piece, column).ok_or(Why::NoRoom)?;
            let mut held = None;
            for press in [0.0, 0.33, 0.66, 1.0] {
                // the ground gives way more than a piece does
                let give = if touch - bare < height * 0.05 { overlap.max(0.3) } else { overlap };
                let y = touch - (sink + give * press) * height;
                let contact = self.grid.contact(piece, column, y);
                if contact.steady {
                    held = Some((y, contact));
                    break;
                }
                if press == 1.0 {
                    // off the middle of what touches it, or outward when that is all round
                    let [x, z] = self.grid.at(column);
                    let out = self.heap.outward([x, z]);
                    let [tx, tz] = contact.toward;
                    let way = if tx.hypot(tz) > 0.5 { norm_or([-tx, 0.0, -tz], out) } else { out };
                    let step = (piece.radius * 0.35 / self.grid.cell).max(1.0);
                    column = [column[0] + (way[0] * step).round() as i32, column[1] + (way[2] * step).round() as i32];
                }
            }
            let Some((y, contact)) = held else { continue };
            self.is_clear(piece, column, y)?;
            // resting on others and not among them
            if touch - bare > height * 0.15 {
                let [x, z] = self.grid.at(column);
                let ground = self.surroundings.ground_at(x, z);
                if y + piece.high[1] > ground + self.heap.height || y > ground + self.heap.limit([x, z]) {
                    return Err(Why::TooHigh);
                }
            }
            return Ok((column, y, holds(&contact.by), contact.cells as f32 / piece.cells.len() as f32));
        }
        Err(Why::NothingHolds)
    }

    // the nearest column in front of the walls and inside the room
    fn keep_in(&self, piece: &Footprint, column: [i32; 2]) -> Result<[i32; 2], Why> {
        let mut column = column;
        let step = |by: f32| {
            if by > 1e-6 {
                (by / self.grid.cell).ceil() as i32
            } else if by < -1e-6 {
                (by / self.grid.cell).floor() as i32
            } else {
                0
            }
        };
        for _ in 0..3 {
            if let Some((lo, hi)) = self.surroundings.bounds {
                for (k, axis) in [(0, 0), (1, 2)] {
                    if piece.high[axis] - piece.low[axis] > hi[axis] - lo[axis] {
                        return Err(Why::NoRoom);
                    }
                    let x = self.grid.at(column)[k];
                    column[k] += step((lo[axis] - x - piece.low[axis]).max(0.0) + (hi[axis] - x - piece.high[axis]).min(0.0));
                }
            }
            for (wall, reach) in self.surroundings.walls.iter().zip(&piece.walls) {
                let normal = wall.normal();
                if normal[1].abs() > 0.5 {
                    continue;
                }
                let [x, z] = self.grid.at(column);
                let [along, _, front] = wall.coords([x, self.surroundings.ground_at(x, z), z]);
                let behind = -(front + reach[2][0]);
                if behind > 1e-5 && along + reach[0][1] > 0.0 && along + reach[0][0] < wall.size()[0] {
                    let level = normal[0].hypot(normal[2]);
                    column = [column[0] + step(normal[0] / level * behind / level), column[1] + step(normal[2] / level * behind / level)];
                }
            }
        }
        Ok(column)
    }

    fn is_clear(&self, piece: &Footprint, column: [i32; 2], y: f32) -> Result<(), Why> {
        let [x, z] = self.grid.at(column);
        let middle = [x, y, z];
        let (low, high) = (add(middle, piece.low), add(middle, piece.high));
        if let Some((lo, hi)) = self.surroundings.bounds {
            // what is under the floor is cut off there, so only the other five sides stop it
            if [0, 2].iter().any(|i| low[*i] < lo[*i] - 1e-4) || (0..3).any(|i| high[i] > hi[i] + 1e-4) {
                return Err(Why::NoRoom);
            }
        }
        for (wall, reach) in self.surroundings.walls.iter().zip(&piece.walls) {
            let at = wall.coords(middle);
            let size = wall.size();
            let over = (0..2).all(|i| at[i] + reach[i][1] > 0.0 && at[i] + reach[i][0] < size[i]);
            if over && at[2] + reach[2][0] < -1e-4 {
                return Err(Why::NoRoom);
            }
        }
        for thing in &self.surroundings.avoid {
            let near = [0, 1, 2].map(|i| thing.centre[i].clamp(low[i], high[i]) - thing.centre[i]);
            let hit = if thing.ball { dot(near, near).sqrt() < thing.half[0] } else { (0..3).all(|i| near[i].abs() < thing.half[i]) };
            if hit {
                return Err(Why::KeptClear);
            }
        }
        Ok(())
    }

    // stood on its end against a wall or the pile's own side
    fn lean(&self, piece: &PieceFile, rolls: &Rolls, solid: &Solid, size: f32, at: [f32; 2], rng: &mut Rng) -> Result<Rested, Why> {
        let order = axis_order(solid);
        let (sink, overlap) = (rolls.value(piece, "sink"), piece.number("overlap"));
        let stray = rolls.value(piece, "tilt") * rng.signed();
        let ground = self.surroundings.ground_at(at[0], at[1]);
        let wall = self
            .surroundings
            .walls
            .iter()
            .filter(|w| w.normal()[1].abs() < 0.5)
            .map(|w| (w, w.coords([at[0], ground, at[1]])))
            .filter(|(w, c)| c[2] < size * 1.2 && c[0] > 0.0 && c[0] < w.size()[0])
            .min_by(|a, b| a.1[2].total_cmp(&b.1[2]));
        let toward = match &wall {
            Some((w, _)) => {
                let n = w.normal();
                norm_or([-n[0], 0.0, -n[2]], [1.0, 0.0, 0.0])
            }
            None => mul(self.heap.outward(at), -1.0),
        };
        let mut why = Why::NothingHolds;
        for angle in [16.0, 30.0, 45.0, 60.0] {
            let across = rotate([-toward[2], 0.0, toward[0]], [0.0, 1.0, 0.0], stray * 0.5);
            let up = add(mul([0.0, 1.0, 0.0], f32::cos(f32::to_radians(angle))), mul(toward, f32::sin(f32::to_radians(angle))));
            // its long side up, its second across, its thin side to what it leans on
            let axes = rest_axes(order[0], false, across, [order[1], order[0], order[2]]);
            let axes = tilted(axes, up);
            let footprint = self.footprint(solid, &axes, size);
            let height = footprint.height();
            for step in 0..5 {
                let near = step as f32 * size * 0.2;
                let start = match &wall {
                    // just touching it, wherever that is
                    Some((w, c)) => {
                        let i = self
                            .surroundings
                            .walls
                            .iter()
                            .position(|x| x == *w)
                            .unwrap_or(0);
                        let away = c[2] + footprint.walls[i][2][0];
                        [at[0] + toward[0] * away, at[1] + toward[2] * away]
                    }
                    None => [at[0] + toward[0] * near, at[1] + toward[2] * near],
                };
                let column = self.keep_in(&footprint, self.grid.column(start[0], start[1]))?;
                let Some((touch, _)) = self.grid.drop(&footprint, column) else { break };
                for press in [0.0, 0.5, 1.0] {
                    let y = touch - (sink + overlap * press) * height;
                    let contact = self.grid.contact(&footprint, column, y);
                    let leans = wall.is_some() || (contact.steady && contact.by.iter().any(|x| *x != GROUND));
                    if !leans {
                        continue;
                    }
                    if let Err(x) = self.is_clear(&footprint, column, y) {
                        why = x;
                        continue;
                    }
                    let mut holds = holds(&contact.by);
                    if wall.is_some() {
                        holds.push(Hold::Wall);
                    }
                    let touching = contact.cells as f32 / footprint.cells.len() as f32;
                    return Ok((footprint, axes, column, y, holds, touching.max(0.05)));
                }
                if wall.is_some() {
                    break;
                }
            }
        }
        Err(why)
    }
}

type Rested = (Footprint, [V3; 3], [i32; 2], f32, Vec<Hold>, f32);

fn turn(axes: &[V3; 3], p: V3) -> V3 {
    [0, 1, 2].map(|i| axes[0][i] * p[0] + axes[1][i] * p[1] + axes[2][i] * p[2])
}

fn holds(by: &[u32]) -> Vec<Hold> {
    by.iter()
        .map(|x| match *x {
            GROUND => Hold::Ground,
            CORE => Hold::Core,
            n => Hold::Piece(n as usize),
        })
        .collect()
}
