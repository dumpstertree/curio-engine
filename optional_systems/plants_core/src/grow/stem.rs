use crate::grow::maths::{V3, lerp, norm};
use crate::{Hold, StemPoint};

/// A trunk, branch, root, frond or climber stem as it grew.
#[derive(Debug, Clone, PartialEq)]
pub struct Stem {
    /// Index into the plant's layers, parents first.
    pub layer: usize,
    pub depth: usize,
    pub points: Vec<StemPoint>,
    /// Metres from base to tip.
    pub length: f32,
    /// Its random choices come from this.
    pub key: u64,
    /// How jagged its snapped end is; none when it is whole.
    pub broken: Option<f32>,
    /// Its foot is at the ground, so it may flare.
    pub grounded: bool,
    /// How it is carried at its base.
    pub hold: Hold,
}

impl Stem {
    /// The point `t` of the way along, between cuts.
    pub fn at(&self, t: f32) -> crate::StemPoint {
        let n = self.points.len();
        if n == 1 {
            return self.points[0];
        }
        let last = self.points[n - 1].t.max(1e-6);
        let t = t.clamp(0.0, 1.0) * last;
        let i = self
            .points
            .iter()
            .position(|p| p.t >= t)
            .unwrap_or(n - 1)
            .max(1);
        let (a, b) = (self.points[i - 1], self.points[i]);
        let f = if b.t > a.t { (t - a.t) / (b.t - a.t) } else { 0.0 };
        StemPoint {
            position: lerp(a.position, b.position, f),
            direction: norm(lerp(a.direction, b.direction, f)),
            side: norm(lerp(a.side, b.side, f)),
            radius: a.radius + (b.radius - a.radius) * f,
            t,
            swing: a.swing + (b.swing - a.swing) * f,
            facing: a.facing.or(b.facing),
        }
    }

    /// How what grows at a point of it is carried.
    pub fn hold_at(&self, point: &StemPoint) -> Hold {
        Hold { swing: point.swing, ..self.hold }
    }

    pub fn tip(&self) -> V3 {
        self.points.last().map_or([0.0; 3], |p| p.position)
    }

    pub fn base_radius(&self) -> f32 {
        self.points.first().map_or(0.0, |p| p.radius)
    }
}
