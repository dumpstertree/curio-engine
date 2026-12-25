use crate::shape::solid::bounds;
use design_core::Surface;
use design_core::maths::{V3, dot, norm};

/// A turned piece seen from above: its underside and top over each column of the height grid it covers, from its middle.
#[derive(Debug, Clone)]
pub struct Footprint {
    pub points: Vec<V3>,
    pub low: V3,
    pub high: V3,
    /// Columns along x and z from the middle's, the height of its underside there, and of its top.
    pub cells: Vec<(i32, i32, f32, f32)>,
    /// For each wall, how far it reaches from its middle along the wall, up it, and in front of it: least and most.
    pub walls: Vec<[[f32; 2]; 3]>,
    /// Half its size across the ground.
    pub radius: f32,
}

impl Footprint {
    pub fn new(points: Vec<V3>, faces: impl Iterator<Item = [u32; 3]>, cell: f32, walls: &[Surface]) -> Footprint {
        let (low, high) = bounds(&points);
        let from = [(low[0] / cell).floor() as i32, (low[2] / cell).floor() as i32];
        let size = [(high[0] / cell).ceil() as i32 - from[0] + 1, (high[2] / cell).ceil() as i32 - from[1] + 1].map(|x| x.max(1) as usize);
        let mut under = vec![f32::MAX; size[0] * size[1]];
        let mut over = vec![f32::MIN; size[0] * size[1]];
        for face in faces {
            columns(face.map(|i| points[i as usize]), cell, |i, j, y| {
                let at = (j - from[1]) as usize * size[0] + (i - from[0]) as usize;
                under[at] = under[at].min(y);
                over[at] = over[at].max(y);
            });
        }
        let mut cells: Vec<(i32, i32, f32, f32)> = vec![];
        for (at, (y0, y1)) in under.iter().zip(&over).enumerate() {
            if y0 <= y1 {
                cells.push(((at % size[0]) as i32 + from[0], (at / size[0]) as i32 + from[1], *y0, *y1));
            }
        }
        let mut points = points;
        let (mut low, mut high) = (low, high);
        if cells.is_empty() {
            // it falls between the columns: its lowest point is moved onto one
            let lowest = points
                .iter()
                .copied()
                .min_by(|a, b| a[1].total_cmp(&b[1]))
                .unwrap_or_default();
            for p in points.iter_mut().chain([&mut low, &mut high]) {
                p[0] -= lowest[0];
                p[2] -= lowest[2];
            }
            cells.push((0, 0, low[1], high[1]));
        }
        let walls = walls
            .iter()
            .map(|wall| {
                [norm(wall.u), norm(wall.v), wall.normal()].map(|way| {
                    points
                        .iter()
                        .map(|p| dot(*p, way))
                        .fold([f32::MAX, f32::MIN], |x, d| [x[0].min(d), x[1].max(d)])
                })
            })
            .collect();
        Footprint {
            radius: (high[0] - low[0]).max(high[2] - low[2]) * 0.5,
            points,
            low,
            high,
            cells,
            walls,
        }
    }

    pub fn height(&self) -> f32 {
        self.high[1] - self.low[1]
    }
}

/// Every column of a grid `cell` apart that passes through `triangle`, with its height there.
pub fn columns(triangle: [V3; 3], cell: f32, mut each: impl FnMut(i32, i32, f32)) {
    let [a, b, c] = triangle;
    let area = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
    if area.abs() < 1e-12 {
        return;
    }
    let least = |i: usize| (a[i].min(b[i]).min(c[i]) / cell).ceil() as i32;
    let most = |i: usize| (a[i].max(b[i]).max(c[i]) / cell).floor() as i32;
    let (per_z, per_x) = (1.0 / area, cell / area);
    for j in least(2)..=most(2) {
        let z = j as f32 * cell;
        let i0 = least(0);
        let x = i0 as f32 * cell;
        let mut v = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) * per_z;
        let mut w = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) * per_z;
        for i in i0..=most(0) {
            if v >= -1e-5 && w >= -1e-5 && v + w <= 1.0 + 1e-5 {
                each(i, j, a[1] + (b[1] - a[1]) * v + (c[1] - a[1]) * w);
            }
            v += (c[2] - a[2]) * per_x;
            w -= (b[2] - a[2]) * per_x;
        }
    }
}
