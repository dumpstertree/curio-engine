use crate::grow::maths::{V3, add, cross, dot, len, mul, norm, sub};

/// A flat piece of wall, floor or ceiling: the corner `origin` and its two edges. Its front is `u × v`, where a climber grows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    pub origin: V3,
    pub u: V3,
    pub v: V3,
}

impl Surface {
    pub fn new(origin: V3, u: V3, v: V3) -> Surface {
        Surface { origin, u, v }
    }

    pub fn normal(&self) -> V3 {
        norm(cross(self.u, self.v))
    }

    pub fn size(&self) -> [f32; 2] {
        [len(self.u), len(self.v)]
    }

    /// The point at metres `a` along `u` and `b` along `v`, `out` in front of it.
    pub fn point(&self, a: f32, b: f32, out: f32) -> V3 {
        let [su, sv] = self.size();
        add(add(add(self.origin, mul(self.u, a / su.max(1e-6))), mul(self.v, b / sv.max(1e-6))), mul(self.normal(), out))
    }

    /// Metres along `u` and `v`, and in front, of `p`.
    pub fn coords(&self, p: V3) -> [f32; 3] {
        let d = sub(p, self.origin);
        [dot(d, norm(self.u)), dot(d, norm(self.v)), dot(d, self.normal())]
    }

    /// Whether `p` lies over the surface, seen along its normal.
    pub fn covers(&self, p: V3) -> bool {
        let [a, b, _] = self.coords(p);
        let [su, sv] = self.size();
        (-1e-4..=su + 1e-4).contains(&a) && (-1e-4..=sv + 1e-4).contains(&b)
    }

    pub fn is_floor(&self) -> bool {
        self.normal()[1] > 0.5
    }

    pub fn is_ceiling(&self) -> bool {
        self.normal()[1] < -0.5
    }
}
