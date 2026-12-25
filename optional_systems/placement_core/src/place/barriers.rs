use crate::Shape;
use crate::maths::length;
use crate::space::shape::{inside, nearest_on_segment, sides};

/// The shapes that stop a `near` map.
pub struct Barriers<'a> {
    segments: Vec<([f32; 2], [f32; 2])>,
    discs: Vec<[f32; 3]>,
    areas: Vec<&'a Vec<[f32; 2]>>,
}

impl<'a> Barriers<'a> {
    pub fn new(shapes: &[&'a Shape]) -> Barriers<'a> {
        let areas: Vec<&Vec<[f32; 2]>> = shapes.iter().flat_map(|x| &x.areas).collect();
        let lines = shapes
            .iter()
            .flat_map(|x| &x.lines)
            .flat_map(|x| x.windows(2).map(|w| (w[0], w[1])));
        Barriers {
            segments: lines.chain(areas.iter().flat_map(|x| sides(x))).collect(),
            discs: shapes
                .iter()
                .flat_map(|x| x.points.clone())
                .filter(|x| x[2] > 0.0)
                .collect(),
            areas,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty() && self.discs.is_empty()
    }

    /// Whether one of them is between `a` and `b`. One that only touches an end is not, so a lamp can hang on a wall.
    pub fn between(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        let reach = length(b[0] - a[0], b[1] - a[1]);
        if reach <= 1e-6 {
            return false;
        }
        let margin = (1e-3 / reach).min(0.25);
        let (low, high) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
        let apart = |p: [f32; 2], q: [f32; 2]| (0..2).any(|i| p[i].max(q[i]) < low[i] || p[i].min(q[i]) > high[i]);
        self.segments
            .iter()
            .any(|(p, q)| !apart(*p, *q) && crosses(a, b, *p, *q, margin))
            || self
                .discs
                .iter()
                .any(|d| nearest_on_segment(a, b, [d[0], d[1]]).1 < d[2] * 0.999)
            || self
                .areas
                .iter()
                .any(|x| inside(x, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]))
    }
}

fn crosses(a: [f32; 2], b: [f32; 2], p: [f32; 2], q: [f32; 2], margin: f32) -> bool {
    let (d, e) = ([b[0] - a[0], b[1] - a[1]], [q[0] - p[0], q[1] - p[1]]);
    let cross = d[0] * e[1] - d[1] * e[0];
    if cross == 0.0 {
        return false;
    }
    let f = [p[0] - a[0], p[1] - a[1]];
    let t = (f[0] * e[1] - f[1] * e[0]) / cross;
    let u = (f[0] * d[1] - f[1] * d[0]) / cross;
    t > margin && t < 1.0 - margin && (0.0..=1.0).contains(&u)
}
