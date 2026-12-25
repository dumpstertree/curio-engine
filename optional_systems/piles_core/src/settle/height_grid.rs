use crate::settle::contact::Contact;
use crate::settle::footprint::{Footprint, columns};
use design_core::maths::V3;

pub const GROUND: u32 = u32::MAX;
pub const CORE: u32 = u32::MAX - 1;

/// The top of the pile so far, as heights at columns `cell` metres apart, and what is on top at each.
#[derive(Debug, Clone)]
pub struct HeightGrid {
    pub cell: f32,
    from: [i32; 2],
    size: [usize; 2],
    top: Vec<f32>,
    // the ground, or the mound over it
    base: Vec<f32>,
    by: Vec<u32>,
}

impl HeightGrid {
    /// Over `half` metres each way from the origin, at the height `ground` gives.
    pub fn new(half: [f32; 2], cell: f32, ground: impl Fn(f32, f32) -> f32) -> HeightGrid {
        let reach = half.map(|x| (x / cell).ceil() as i32 + 1);
        let from = [-reach[0], -reach[1]];
        let size = reach.map(|x| x as usize * 2 + 1);
        let mut top = Vec::with_capacity(size[0] * size[1]);
        for j in 0..size[1] {
            for i in 0..size[0] {
                top.push(ground((i as i32 + from[0]) as f32 * cell, (j as i32 + from[1]) as f32 * cell));
            }
        }
        HeightGrid {
            cell,
            from,
            size,
            base: top.clone(),
            by: vec![GROUND; top.len()],
            top,
        }
    }

    pub fn column(&self, x: f32, z: f32) -> [i32; 2] {
        [x, z].map(|v| (v / self.cell).round() as i32)
    }

    pub fn at(&self, column: [i32; 2]) -> [f32; 2] {
        column.map(|x| x as f32 * self.cell)
    }

    fn index(&self, i: i32, j: i32) -> Option<usize> {
        let (i, j) = (i - self.from[0], j - self.from[1]);
        (i >= 0 && j >= 0 && (i as usize) < self.size[0] && (j as usize) < self.size[1]).then(|| j as usize * self.size[0] + i as usize)
    }

    /// The top nearest to `x`, `z`; that of the grid's edge beyond it.
    pub fn top_at(&self, x: f32, z: f32) -> f32 {
        let [i, j] = self.column(x, z);
        let i = (i - self.from[0]).clamp(0, self.size[0] as i32 - 1) as usize;
        let j = (j - self.from[1]).clamp(0, self.size[1] as i32 - 1) as usize;
        self.top[j * self.size[0] + i]
    }

    pub fn by_at(&self, x: f32, z: f32) -> u32 {
        let [i, j] = self.column(x, z);
        self.index(i, j).map_or(GROUND, |at| self.by[at])
    }

    /// Adds the mound `triangles`, which the pile then stands on as it does on the ground.
    pub fn add_core(&mut self, triangles: impl Iterator<Item = [V3; 3]>) {
        for triangle in triangles {
            columns(triangle, self.cell, |i, j, y| {
                if let Some(at) = self.index(i, j)
                    && y > self.top[at]
                {
                    self.top[at] = y;
                    self.base[at] = y;
                    self.by[at] = CORE;
                }
            });
        }
    }

    /// The height of the middle of `piece` when it is lowered at `column` until it touches, and that height if only the
    /// ground and mound were there. None where part of it is off the grid.
    pub fn drop(&self, piece: &Footprint, column: [i32; 2]) -> Option<(f32, f32)> {
        let (mut y, mut bare) = (f32::MIN, f32::MIN);
        for (i, j, under, _) in &piece.cells {
            let at = self.index(column[0] + i, column[1] + j)?;
            y = y.max(self.top[at] - under);
            bare = bare.max(self.base[at] - under);
        }
        Some((y, bare))
    }

    /// Where `piece` touches with its middle at height `y`.
    pub fn contact(&self, piece: &Footprint, column: [i32; 2], y: f32) -> Contact {
        let near = piece.height() * 0.01 + 1e-4;
        let mut out = Contact::default();
        // eighths of a turn round its middle that it is touched in
        let mut sides = 0u8;
        for (i, j, under, _) in &piece.cells {
            let Some(at) = self.index(column[0] + i, column[1] + j) else { continue };
            if y + under - self.top[at] > near {
                continue;
            }
            out.cells += 1;
            out.toward[0] += *i as f32;
            out.toward[1] += *j as f32;
            if !out.by.contains(&self.by[at]) {
                out.by.push(self.by[at]);
            }
            if *i != 0 || *j != 0 {
                let eighth = match (*j >= 0, *i >= 0, i.abs() > j.abs()) {
                    (true, true, true) => 0,
                    (true, true, false) => 1,
                    (true, false, false) => 2,
                    (true, false, true) => 3,
                    (false, false, true) => 4,
                    (false, false, false) => 5,
                    (false, true, false) => 6,
                    (false, true, true) => 7,
                };
                sides |= 1 << eighth;
            }
        }
        out.toward = out.toward.map(|x| x / out.cells.max(1) as f32);
        let open = (0..8).any(|k| (0..4).all(|n| sides >> ((k + n) % 8) & 1 == 0));
        // too small to tell its sides apart: any touch holds it
        out.steady = out.cells > 0 && (!open || piece.cells.len() < 9);
        out
    }

    pub fn add(&mut self, piece: &Footprint, column: [i32; 2], y: f32, number: u32) {
        for (i, j, _, over) in &piece.cells {
            if let Some(at) = self.index(column[0] + i, column[1] + j)
                && y + over > self.top[at]
            {
                self.top[at] = y + over;
                self.by[at] = number;
            }
        }
    }

    /// How dark it is at `p`: the share of the sky that pieces within `reach` metres hide, 0 to 1.
    pub fn darkness(&self, p: V3, reach: f32) -> f32 {
        let hidden = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]].map(|[x, z]| ((self.top_at(p[0] + x * reach, p[2] + z * reach) - p[1]) / reach).clamp(0.0, 1.0));
        hidden.iter().sum::<f32>() / 4.0
    }
}
