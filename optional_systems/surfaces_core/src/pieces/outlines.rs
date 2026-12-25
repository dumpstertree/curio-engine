use crate::Skin;
use crate::pieces::piece::Piece;
use design_core::maths::V3;
use std::collections::HashMap;

// metres of a cell things are looked up by
const CELL: f32 = 0.5;
// metres round an outline within which its joint is told apart from another's
const JOINT: f32 = 0.25;

/// A skin made ready to be asked what is where on it.
#[derive(Debug, Clone, Default)]
pub struct Outlines {
    pieces: Vec<Vec<[f32; 2]>>,
    piece_cells: HashMap<[i32; 2], Vec<u32>>,
    triangles: Vec<([V3; 3], V3)>,
    triangle_cells: HashMap<[i32; 2], Vec<u32>>,
}

fn cells(points: impl Iterator<Item = [f32; 2]>, more: f32, mut add: impl FnMut([i32; 2])) {
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in points {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i] - more);
            hi[i] = hi[i].max(p[i] + more);
        }
    }
    let cell = |x: f32| (x.clamp(-1e4, 1e4) / CELL).floor() as i32;
    for y in cell(lo[1])..=cell(hi[1]) {
        for x in cell(lo[0])..=cell(hi[0]) {
            add([x, y]);
        }
    }
}

impl Outlines {
    pub fn new(skin: &Skin) -> Outlines {
        let mut out = Outlines {
            pieces: skin
                .pieces
                .iter()
                .filter(|x| x.len() >= 3 && x.iter().flatten().all(|v| v.is_finite()))
                .cloned()
                .collect(),
            triangles: skin
                .triangles
                .iter()
                .filter(|t| t.iter().flatten().all(|v| v.is_finite()))
                .map(|t| (*t, Skin::normal(t)))
                .collect(),
            ..Outlines::default()
        };
        for (i, piece) in out.pieces.iter().enumerate() {
            cells(piece.iter().copied(), JOINT, |x| out.piece_cells.entry(x).or_default().push(i as u32));
        }
        for (i, (triangle, _)) in out.triangles.iter().enumerate() {
            cells(triangle.iter().map(|p| [p[0], p[1]]), 0.0, |x| out.triangle_cells.entry(x).or_default().push(i as u32));
        }
        out
    }

    pub fn has_pieces(&self) -> bool {
        !self.pieces.is_empty()
    }

    /// The piece at metres along and up. `rate` is which way the sheet's first axis goes along the face; its second goes
    /// down.
    pub fn piece(&self, at: [f32; 2], sheet: impl Fn([f32; 2]) -> [f32; 2], rate: f32) -> Option<Piece> {
        let mut best: Option<(f32, u32, [f32; 2])> = None;
        for i in self
            .piece_cells
            .get(&at.map(|x| (x / CELL).floor() as i32))
            .into_iter()
            .flatten()
        {
            let (edge, out) = inside(&self.pieces[*i as usize], at);
            if best.is_none_or(|x| edge > x.0) {
                best = Some((edge, *i, out));
            }
        }
        let (edge, i, out) = best?;
        let corners = &self.pieces[i as usize];
        let ends = |k: usize| {
            corners
                .iter()
                .fold([f32::MAX, f32::MIN], |x, p| [x[0].min(p[k]), x[1].max(p[k])])
        };
        let (x, y) = (ends(0), ends(1));
        let middle = [(x[0] + x[1]) * 0.5, (y[0] + y[1]) * 0.5];
        Some(Piece {
            id: [i as i64, 0],
            middle: sheet(middle),
            local: [(at[0] - middle[0]) * rate, middle[1] - at[1]],
            half: [(x[1] - x[0]) * 0.5, (y[1] - y[0]) * 0.5],
            edge,
            other_edge: edge,
            out: [out[0] * rate, -out[1]],
            lit: out[1] > out[0].abs(),
        })
    }

    /// The way the front-most triangle there faces: along, up and out.
    pub fn normal(&self, at: [f32; 2]) -> Option<V3> {
        self.triangle_cells
            .get(&at.map(|x| (x / CELL).floor() as i32))?
            .iter()
            .filter_map(|i| {
                let (t, normal) = &self.triangles[*i as usize];
                Some((depth(t, at).filter(|_| normal[2] > 0.0)?, *normal))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }
}

// how far out a triangle is at `at`; none beside it
fn depth(t: &[V3; 3], at: [f32; 2]) -> Option<f32> {
    let cross = |a: V3, b: V3, p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let area = cross(t[0], t[1], [t[2][0], t[2][1]]);
    if area.abs() < 1e-9 {
        return None;
    }
    let w = [cross(t[1], t[2], at), cross(t[2], t[0], at), cross(t[0], t[1], at)].map(|x| x / area);
    w.iter()
        .all(|x| *x >= -1e-4)
        .then(|| (0..3).map(|i| w[i] * t[i][2]).sum())
}

// metres in from the nearest side of an outline, less than 0 outside it, and the way to that side
fn inside(corners: &[[f32; 2]], at: [f32; 2]) -> (f32, [f32; 2]) {
    let mut best = (f32::INFINITY, [0.0, 1.0]);
    let mut is_in = false;
    for i in 0..corners.len() {
        let (a, b) = (corners[i], corners[(i + 1) % corners.len()]);
        if (a[1] > at[1]) != (b[1] > at[1]) && at[0] < a[0] + (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]) {
            is_in = !is_in;
        }
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = (d[0] * d[0] + d[1] * d[1]).max(1e-12);
        let t = (((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0);
        let to = [a[0] + d[0] * t - at[0], a[1] + d[1] * t - at[1]];
        let far = to[0].hypot(to[1]);
        if far < best.0 {
            best = (far, if far > 1e-6 { to.map(|x| x / far) } else { best.1 });
        }
    }
    if is_in { best } else { (-best.0, best.1.map(|x| -x)) }
}
