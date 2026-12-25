use crate::maths::length;

/// A named shape of a space: any number of points, lines and areas. What the name means is the game's business.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shape {
    pub name: String,
    /// Each one's place across and along the space, and its radius.
    pub points: Vec<[f32; 3]>,
    /// Each one's corners, joined in turn.
    pub lines: Vec<Vec<[f32; 2]>>,
    /// Each one's corners; the last joins the first.
    pub areas: Vec<Vec<[f32; 2]>>,
}

impl Shape {
    pub fn new(name: &str) -> Shape {
        Shape { name: name.to_string(), ..Default::default() }
    }

    pub fn point(mut self, x: f32, z: f32, radius: f32) -> Shape {
        self.points.push([x, z, radius]);
        self
    }

    pub fn line(mut self, corners: &[[f32; 2]]) -> Shape {
        self.lines.push(corners.to_vec());
        self
    }

    pub fn area(mut self, corners: &[[f32; 2]]) -> Shape {
        self.areas.push(corners.to_vec());
        self
    }

    /// The nearest place on the shape and how far it is; inside a point's radius or an area that is where one stands.
    pub fn nearest(&self, at: [f32; 2]) -> Option<([f32; 2], f32)> {
        let points = self.points.iter().map(|p| nearest_on_point(*p, at));
        let lines = self.lines.iter().map(|x| nearest_on_line(x, at));
        let areas = self.areas.iter().map(|x| nearest_on_area(x, at));
        points
            .chain(lines)
            .chain(areas)
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How far it is from `at`; endless when the shape is empty.
    pub fn distance(&self, at: [f32; 2]) -> f32 {
        self.nearest(at).map_or(f32::INFINITY, |x| x.1)
    }
}

pub(crate) fn nearest_on_point([x, z, radius]: [f32; 3], at: [f32; 2]) -> ([f32; 2], f32) {
    let (dx, dz) = (at[0] - x, at[1] - z);
    let l = length(dx, dz);
    if l <= radius {
        return (at, 0.0);
    }
    ([x + dx / l * radius, z + dz / l * radius], l - radius)
}

pub(crate) fn nearest_on_segment(a: [f32; 2], b: [f32; 2], at: [f32; 2]) -> ([f32; 2], f32) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = if l2 <= 0.0 { 0.0 } else { (((at[0] - a[0]) * d[0] + (at[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) };
    let p = [a[0] + d[0] * t, a[1] + d[1] * t];
    (p, length(at[0] - p[0], at[1] - p[1]))
}

pub(crate) fn nearest_on_line(corners: &[[f32; 2]], at: [f32; 2]) -> ([f32; 2], f32) {
    corners
        .windows(2)
        .map(|w| nearest_on_segment(w[0], w[1], at))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((at, f32::INFINITY))
}

/// The sides of an area, the last joining the first.
pub(crate) fn sides(corners: &[[f32; 2]]) -> impl Iterator<Item = ([f32; 2], [f32; 2])> + '_ {
    (0..corners.len()).map(|i| (corners[i], corners[(i + 1) % corners.len()]))
}

pub(crate) fn inside(corners: &[[f32; 2]], at: [f32; 2]) -> bool {
    sides(corners)
        .filter(|(a, b)| (a[1] > at[1]) != (b[1] > at[1]) && at[0] < a[0] + (b[0] - a[0]) * (at[1] - a[1]) / (b[1] - a[1]))
        .count()
        % 2
        == 1
}

pub(crate) fn nearest_on_area(corners: &[[f32; 2]], at: [f32; 2]) -> ([f32; 2], f32) {
    if inside(corners, at) {
        return (at, 0.0);
    }
    sides(corners)
        .map(|(a, b)| nearest_on_segment(a, b, at))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((at, f32::INFINITY))
}
