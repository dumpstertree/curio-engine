use crate::{Curve, PileFile, Setting};
use design_core::maths::V3;
use design_core::noise::noise;

// a ring's crest and half its breadth, as shares of the pile's radius
const RING: (f32, f32) = (0.72, 0.28);

#[derive(Debug, Clone, PartialEq)]
enum Outline {
    Round,
    Ragged(u64),
    Ring,
    Row,
    Drawn(Curve),
}

/// A pile's shape as a whole: its outline from above, and how high it may heap from the middle to the edge.
#[derive(Debug, Clone, PartialEq)]
pub struct HeapShape {
    /// Half its length along x and half its width along z, in metres.
    pub half: [f32; 2],
    pub height: f32,
    pub core: bool,
    outline: Outline,
    profile: Curve,
}

impl HeapShape {
    /// The heap of `pile` made `scale` times as large; `seed` shapes a ragged edge.
    pub fn new(pile: &PileFile, scale: f32, seed: u64) -> HeapShape {
        let width = pile.number("heap.width") * scale;
        HeapShape {
            half: [width * pile.number("heap.long") * 0.5, width * 0.5],
            height: pile.number("heap.height") * scale,
            core: pile.get("heap.core").toggle(),
            outline: match pile.get("heap.outline") {
                Setting::Curve(x) => Outline::Drawn(x),
                x => match x.text() {
                    "ragged" => Outline::Ragged(seed),
                    "ring" => Outline::Ring,
                    "row" => Outline::Row,
                    _ => Outline::Round,
                },
            },
            profile: match pile.get("heap.profile") {
                Setting::Curve(x) => x,
                _ => Curve::default(),
            },
        }
    }

    // the outline's radius `round` of a whole turn from +x, as a share of a plain round one's
    fn radius(&self, round: f32) -> f32 {
        match &self.outline {
            Outline::Ragged(seed) => {
                let a = round * std::f32::consts::TAU;
                (0.82 + 0.45 * noise([a.cos() * 1.9, a.sin() * 1.9, 0.5], *seed)).clamp(0.45, 1.2)
            }
            Outline::Drawn(curve) => {
                let round = round.rem_euclid(1.0);
                let (Some(first), Some(last)) = (curve.points.first(), curve.points.last()) else { return 1.0 };
                // joined up from the last point round to the first
                let gap = first[0] + 1.0 - last[0];
                let past = if round > last[0] { round - last[0] } else { round + 1.0 - last[0] };
                let r = if (first[0]..=last[0]).contains(&round) || gap <= 1e-6 { curve.at(round) } else { last[1] + (first[1] - last[1]) * past / gap };
                r.max(0.02)
            }
            _ => 1.0,
        }
    }

    /// Its middle is a line with two sides, not a point.
    pub fn is_banked(&self) -> bool {
        matches!(self.outline, Outline::Ring | Outline::Row)
    }

    /// The x and z at `out` from its middle (0) to its edge (1), `round` its length or a turn from 0 to 1. `side`, -1 or
    /// 1, is the side of the crest of a ring or a row.
    pub fn place(&self, out: f32, round: f32, side: f32) -> [f32; 2] {
        if self.outline == Outline::Row {
            return [(round * 2.0 - 1.0) * self.half[0], side * out * self.half[1]];
        }
        let r = if self.outline == Outline::Ring { (RING.0 + RING.1 * out * side).max(0.0) } else { out * self.radius(round) };
        let (s, c) = (round * std::f32::consts::TAU).sin_cos();
        [c * r * self.half[0], s * r * self.half[1]]
    }

    /// How far out `at` is: 0 in the middle, 1 at the edge, more beyond it.
    pub fn measure(&self, at: [f32; 2]) -> f32 {
        let [x, z] = [at[0] / self.half[0].max(1e-4), at[1] / self.half[1].max(1e-4)];
        match self.outline {
            Outline::Row => z.abs().max(if x.abs() > 1.0 { x.abs() } else { 0.0 }),
            Outline::Ring => (x.hypot(z) - RING.0).abs() / RING.1,
            _ => x.hypot(z) / self.radius(z.atan2(x) / std::f32::consts::TAU),
        }
    }

    /// How high it may heap at `at`, over the ground there.
    pub fn limit(&self, at: [f32; 2]) -> f32 {
        let out = self.measure(at);
        if out > 1.0 { 0.0 } else { self.height * self.profile.at(out).clamp(0.0, 1.0) }
    }

    /// The level way out from the middle at `at`.
    pub fn outward(&self, at: [f32; 2]) -> V3 {
        if self.outline == Outline::Row {
            return [0.0, 0.0, if at[1] < 0.0 { -1.0 } else { 1.0 }];
        }
        let l = at[0].hypot(at[1]);
        if l > 1e-5 { [at[0] / l, 0.0, at[1] / l] } else { [1.0, 0.0, 0.0] }
    }

    /// Half the size of a box round everything as far as `out`.
    pub fn reach(&self, out: f32) -> [f32; 2] {
        let widest = match &self.outline {
            Outline::Round => out,
            Outline::Ragged(_) => out * 1.2,
            Outline::Ring => RING.0 + RING.1 * out,
            Outline::Row => return [self.half[0], self.half[1] * out],
            Outline::Drawn(curve) => out * curve.points.iter().map(|p| p[1]).fold(0.02, f32::max),
        };
        self.half.map(|x| x * widest)
    }
}
