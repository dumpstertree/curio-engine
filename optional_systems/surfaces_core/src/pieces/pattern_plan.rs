use crate::PartFile;
use crate::pieces::cobble_cell::CobbleCell;
use crate::pieces::nearby::Nearby;
use crate::pieces::piece::Piece;
use design_core::rng::{Rng, hash};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Slabs,
    Tiles,
    Bricks,
    Cobbles,
    Planks,
}

/// How the pieces lie, worked out for any point of an endless sheet from the seed alone.
#[derive(Debug, Clone)]
pub struct PatternPlan {
    kind: Kind,
    size: [f32; 2],
    pub gap: f32,
    /// Its sine and cosine.
    pub turn: [f32; 2],
    uneven: f32,
    // two pieces side by side are never of one colour, so an even number goes round a column
    chequer: bool,
    seed: u64,
}

fn turned([x, y]: [f32; 2], [s, c]: [f32; 2]) -> [f32; 2] {
    [x * c - y * s, x * s + y * c]
}

impl PatternPlan {
    /// None where there is no pattern.
    pub fn new(file: &PartFile, seed: u64) -> Option<PatternPlan> {
        let kind = match file.text("kind").as_str() {
            "slabs" => Kind::Slabs,
            "tiles" | "plates" => Kind::Tiles,
            "bricks" => Kind::Bricks,
            "cobbles" => Kind::Cobbles,
            "planks" => Kind::Planks,
            _ => return None,
        };
        let (s, c) = file.number("turn").to_radians().sin_cos();
        let size = file.two("size").map(|x| x.max(0.05));
        Some(PatternPlan {
            kind,
            size,
            // some of every piece is left
            gap: file.number("gap").clamp(0.0, size[0].min(size[1]) * 0.8),
            turn: [s, c],
            uneven: file.number("uneven"),
            chequer: file.get("chequer").toggle(),
            seed: Rng::new(&[seed, hash("pattern"), file.number("reseed") as u64]).next(),
        })
    }

    // the slot of a line cut every `step`, each cut moved by up to `stray` of it, and `round` of them to a round
    fn slot(&self, v: f32, step: f32, stray: f32, row: i64, round: Option<i64>) -> (i64, f32, f32) {
        let name = |k: i64| round.map_or(k, |n| k.rem_euclid(n));
        let cut = |k: i64| {
            let by = if stray > 0.0 { stray * 0.5 * Rng::new(&[self.seed, name(k) as u64, row as u64]).signed() } else { 0.0 };
            (k as f32 + by) * step
        };
        let mut k = (v / step).floor() as i64;
        let (mut from, mut to) = (cut(k), cut(k + 1));
        if v < from {
            k -= 1;
            (from, to) = (cut(k), from);
        } else if v >= to {
            k += 1;
            (from, to) = (to, cut(k + 1));
        }
        (name(k), from, to)
    }

    /// The piece at a point of the sheet. `girth` is how far round it is before the sheet meets itself.
    pub fn at(&self, at: [f32; 2], girth: Option<f32>, kept: &mut Nearby) -> Piece {
        if kept.girth != girth {
            *kept = Nearby { girth, ..Default::default() };
        }
        let [s, c] = self.turn;
        let [u, v] = turned(at, [-s, c]);
        if let Some((id, us, vs)) = kept.square
            && u >= us[0]
            && u < us[1]
            && v >= vs[0]
            && v < vs[1]
        {
            return self.square(id, [u, v], us, vs);
        }
        let [mut w, h] = self.size;
        // a whole number of them goes round, unless they are turned
        let round = girth.filter(|_| s.abs() < 1e-4).map(|girth| {
            let n = (girth / w).round().max(1.0) as i64;
            let n = if self.chequer { (n + 1) / 2 * 2 } else { n };
            w = girth / n as f32;
            n
        });
        const ROWS: i64 = 1 << 40;
        const START: i64 = 1 << 41;
        let (row, along, stray) = match self.kind {
            Kind::Cobbles => return self.cobble([u, v], w, round, kept),
            Kind::Slabs => (self.slot(v, h, self.uneven * 0.8, ROWS, None), Some(1.0), self.uneven),
            Kind::Planks => (self.slot(v, h, self.uneven * 0.3, ROWS, None), Some(1.0), self.uneven),
            Kind::Bricks => (self.slot(v, h, self.uneven * 0.1, ROWS, None), None, self.uneven * 0.2),
            Kind::Tiles => (self.slot(v, h, self.uneven * 0.06, ROWS, None), None, self.uneven * 0.06),
        };
        let (j, v0, v1) = row;
        let on = match (along, self.kind) {
            (Some(_), _) => Rng::new(&[self.seed, j as u64, START as u64]).unit() * w,
            (None, Kind::Bricks) if j.rem_euclid(2) == 1 => w * 0.5,
            _ => 0.0,
        };
        // the cuts of a grid run straight through all its rows
        let cuts = if self.kind == Kind::Tiles { 0 } else { j };
        let (i, u0, u1) = self.slot(u + on, w, stray, cuts, round);
        kept.square = Some(([i, j], [u0 - on, u1 - on], [v0, v1]));
        self.square([i, j], [u, v], [u0 - on, u1 - on], [v0, v1])
    }

    fn square(&self, id: [i64; 2], [u, v]: [f32; 2], [u0, u1]: [f32; 2], [v0, v1]: [f32; 2]) -> Piece {
        let [s, c] = self.turn;
        let sides = [(u - u0, [-1.0, 0.0]), (u1 - u, [1.0, 0.0]), (v - v0, [0.0, -1.0]), (v1 - v, [0.0, 1.0])];
        let near = (0..4)
            .min_by(|a, b| sides[*a].0.total_cmp(&sides[*b].0))
            .unwrap_or(0);
        let across = if near < 2 { sides[2].0.min(sides[3].0) } else { sides[0].0.min(sides[1].0) };
        let middle = [(u0 + u1) * 0.5, (v0 + v1) * 0.5];
        let joint = self.gap * 0.5;
        Piece {
            id,
            middle: turned(middle, [s, c]),
            local: [u - middle[0], v - middle[1]],
            half: [((u1 - u0) * 0.5 - joint).max(0.0), ((v1 - v0) * 0.5 - joint).max(0.0)],
            edge: sides[near].0 - joint,
            other_edge: across - joint,
            out: turned(sides[near].1, [s, c]),
            lit: near == 0 || near == 2,
        }
    }

    // the points strewn one to a square that may be the nearest or the next to anywhere in a cell
    fn cobbles(&self, [i, j]: [i64; 2], w: f32, round: Option<i64>, out: &mut Vec<([i64; 2], [f32; 2])>) {
        out.clear();
        let stray = 0.35 + 0.65 * self.uneven;
        for b in j - 2..=j + 2 {
            for a in i - 2..=i + 2 {
                // no point of a corner square two away can be near enough
                if (a - i).abs() + (b - j).abs() > 3 {
                    continue;
                }
                let name = round.map_or(a, |n| a.rem_euclid(n));
                let mut rng = Rng::new(&[self.seed, name as u64, b as u64]);
                // rows half on from each other, as round things lie closest
                let on = if b.rem_euclid(2) == 1 { 0.25 } else { -0.25 };
                let p = [(a as f32 + 0.5 + on + stray * 0.5 * rng.signed()) * w, (b as f32 + 0.5 + stray * 0.5 * rng.signed()) * w];
                out.push(([name, b], p));
            }
        }
        // those further from all of the cell than two others are from any of it can be neither
        let reach = |p: [f32; 2]| {
            let far = [0, 1].map(|k| {
                let (lo, hi) = ([i, j][k] as f32 * w, ([i, j][k] + 1) as f32 * w);
                [(lo - p[k]).max(p[k] - hi).max(0.0), (p[k] - lo).abs().max((p[k] - hi).abs())]
            });
            [0, 1].map(|n| far[0][n].hypot(far[1][n]))
        };
        let mut most: Vec<f32> = out.iter().map(|x| reach(x.1)[1]).collect();
        most.sort_by(f32::total_cmp);
        out.retain(|x| reach(x.1)[0] <= most[1]);
    }

    // the nearest point, and how much nearer it is than the next
    fn cobble(&self, [u, v]: [f32; 2], w: f32, round: Option<i64>, kept: &mut Nearby) -> Piece {
        let cell = [(u / w).floor() as i64, (v / w).floor() as i64];
        const KEPT: usize = 64;
        if kept.cobbles.is_empty() {
            kept.cobbles = vec![CobbleCell::default(); KEPT];
        }
        let near = &mut kept.cobbles[(cell[0] + cell[1] * 9).rem_euclid(KEPT as i64) as usize];
        if near.cell != Some(cell) {
            self.cobbles(cell, w, round, &mut near.points);
            near.cell = Some(cell);
        }
        let mut best = (f32::INFINITY, [0; 2], [0.0; 2]);
        let mut next = best;
        for (id, p) in &near.points {
            let far = (p[0] - u) * (p[0] - u) + (p[1] - v) * (p[1] - v);
            if far < best.0 {
                (next, best) = (best, (far, *id, *p));
            } else if far < next.0 {
                next = (far, *id, *p);
            }
        }
        let [s, c] = self.turn;
        let between = [next.2[0] - best.2[0], next.2[1] - best.2[1]];
        let l = between[0].hypot(between[1]).max(1e-6);
        let out = between.map(|x| x / l);
        // how far it is to the line half way between the two
        let edge = (next.0 - best.0) / (2.0 * l);
        let local = [u - best.2[0], v - best.2[1]];
        Piece {
            id: best.1,
            middle: turned(best.2, [s, c]),
            local,
            half: [w * 0.5 - self.gap * 0.5; 2],
            edge: edge - self.gap * 0.5,
            other_edge: edge - self.gap * 0.5,
            out: turned(out, [s, c]),
            lit: out[0] + out[1] < 0.0,
        }
    }
}
