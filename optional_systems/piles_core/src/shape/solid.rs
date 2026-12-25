use crate::shape::face::{Face, NO_PART};
use design_core::maths::{V3, add, cross, dot, mul, sub};

/// A piece's own shape before it is put down: about 1 long, its middle at the origin.
#[derive(Debug, Clone, PartialEq)]
pub struct Solid {
    pub points: Vec<V3>,
    /// How much of a worn edge each point is on, 0 to 1.
    pub edge: Vec<f32>,
    /// Into a model's own picture; empty for the made shapes.
    pub uv: Vec<[f32; 2]>,
    pub faces: Vec<Face>,
    /// A point `p` as the design or the `.glb` gives it is at `(p - offset) * scale` here.
    pub offset: V3,
    pub scale: V3,
}

impl Default for Solid {
    fn default() -> Solid {
        Solid {
            points: vec![],
            edge: vec![],
            uv: vec![],
            faces: vec![],
            offset: [0.0; 3],
            scale: [1.0; 3],
        }
    }
}

impl Solid {
    pub fn point(&mut self, p: V3, edge: f32) -> u32 {
        self.points.push(p);
        self.edge.push(edge);
        self.points.len() as u32 - 1
    }

    /// The flat polygon `corners` in order round it, turned to face away from `inside`.
    pub fn polygon(&mut self, corners: &[u32], inside: V3) {
        let p = |i: u32| self.points[i as usize];
        // the whole outline's normal, so a corner folded onto its neighbour does not turn it inside out
        let mut normal = [0.0; 3];
        let mut middle = [0.0; 3];
        for (i, c) in corners.iter().enumerate() {
            let next = corners[(i + 1) % corners.len()];
            normal = add(normal, cross(sub(p(*c), inside), sub(p(next), inside)));
            middle = add(middle, mul(p(*c), 1.0 / corners.len() as f32));
        }
        let out = dot(normal, sub(middle, inside)) >= 0.0;
        for i in 1..corners.len() - 1 {
            let (a, b, c) = (corners[0], corners[i], corners[i + 1]);
            self.faces.push(Face {
                corners: if out { [a, b, c] } else { [a, c, b] },
                part: NO_PART,
                smooth: false,
                picture: None,
            });
        }
    }

    /// Its smallest and largest corner.
    pub fn bounds(&self) -> (V3, V3) {
        bounds(&self.points)
    }

    /// Moves its middle to the origin.
    pub fn centre(&mut self) {
        let (lo, hi) = self.bounds();
        let middle = mul(add(lo, hi), 0.5);
        for p in &mut self.points {
            *p = sub(*p, middle);
        }
        for i in 0..3 {
            self.offset[i] += middle[i] / self.scale[i];
        }
    }

    pub fn stretch(&mut self, by: V3) {
        for p in &mut self.points {
            *p = [p[0] * by[0], p[1] * by[1], p[2] * by[2]];
        }
        for i in 0..3 {
            self.scale[i] *= by[i];
        }
    }

    /// Adds `other`, its points moved by `place`. `flip` for a mirror image, which turns every face inside out.
    pub fn add(&mut self, other: &Solid, part: u16, flip: bool, place: impl Fn(V3) -> V3) {
        let first = self.points.len() as u32;
        self.points.extend(other.points.iter().map(|p| place(*p)));
        self.edge.extend(&other.edge);
        self.faces.extend(other.faces.iter().map(|f| {
            let [a, b, c] = f.corners.map(|x| x + first);
            Face {
                corners: if flip { [a, c, b] } else { [a, b, c] },
                part,
                ..*f
            }
        }));
    }
}

/// The smallest and largest corner of a box round `points`.
pub fn bounds(points: &[V3]) -> (V3, V3) {
    if points.is_empty() {
        return ([0.0; 3], [0.0; 3]);
    }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in points {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    (lo, hi)
}
