use crate::maths::length;
use crate::place::rng::{Rng, join};
use crate::place::rule_plan::RulePlan;
use crate::space::shape::sides;
use crate::{At, Shape, Space};

/// Somewhere a rule may try: a square, or a stretch of a line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// What its random choices come from: its place, whatever else there is.
    pub key: u64,
    pub square: usize,
    /// The line, the stretch of it from and to, and the side: 1 or -1.
    pub along: Option<(usize, [f32; 2], f32)>,
}

const MOST_SPOTS: usize = Space::MOST_SQUARES;

impl Spot {
    /// Every spot of the rule on open squares.
    pub fn all(plan: &RulePlan, space: &Space) -> Vec<Spot> {
        let At::Along(name) = &plan.at else {
            return (0..space.squares())
                .filter(|i| space.is_open(*i))
                .map(|square| Spot {
                    key: join(&[(square % space.width) as u64, (square / space.width) as u64]),
                    square,
                    along: None,
                })
                .collect();
        };
        let Some(shape) = space.shape(name) else { return vec![] };
        let mut out = vec![];
        for (line, corners) in lines(shape).iter().enumerate() {
            let whole = line_length(corners);
            let steps = (whole / space.square)
                .round()
                .clamp(1.0, (MOST_SPOTS - out.len()) as f32 / 2.0) as usize;
            for step in 0..steps {
                let stretch = [step, step + 1].map(|x| whole * x as f32 / steps as f32);
                let mut sides = [1.0, -1.0].iter().filter_map(|side| {
                    let at = beside(corners, (stretch[0] + stretch[1]) / 2.0, *side * offset(plan, space));
                    let square = space.square_at(at).filter(|x| space.is_open(*x))?;
                    Some(Spot {
                        key: join(&[line as u64, step as u64, side.to_bits() as u64, 0xa1]),
                        square,
                        along: Some((line, stretch, *side)),
                    })
                });
                // both sides are the same place when it stands on the line itself
                if clearance(plan) > 0.0 { out.extend(sides) } else { out.extend(sides.next()) }
            }
            if out.len() + 2 >= MOST_SPOTS {
                break;
            }
        }
        out
    }

    /// Somewhere in the spot at random, or `further` along the line from its middle.
    pub fn place(&self, plan: &RulePlan, space: &Space, rng: &mut Rng, further: Option<f32>) -> [f32; 2] {
        let Some((line, [from, to], side)) = self.along else {
            let [x, z] = space.centre(self.square);
            let mut jitter = || (rng.unit() - 0.5) * space.square * 0.999;
            return [x + jitter(), z + jitter()];
        };
        let At::Along(name) = &plan.at else { return space.centre(self.square) };
        let lines = space.shape(name).map(lines).unwrap_or_default();
        let Some(corners) = lines.get(line) else { return space.centre(self.square) };
        let at = match further {
            Some(x) => (from + to) / 2.0 + x,
            None => rng.range([from, to]),
        };
        beside(corners, at, side * offset(plan, space))
    }
}

/// The lines of a shape, with the sides of its areas.
pub fn lines(shape: &Shape) -> Vec<Vec<[f32; 2]>> {
    let around = shape
        .areas
        .iter()
        .map(|x| sides(x).map(|s| s.0).chain(x.first().copied()).collect());
    shape.lines.iter().cloned().chain(around).collect()
}

fn line_length(corners: &[[f32; 2]]) -> f32 {
    corners
        .windows(2)
        .map(|w| length(w[1][0] - w[0][0], w[1][1] - w[0][1]))
        .sum()
}

// how far the rule keeps from the line it goes along
fn clearance(plan: &RulePlan) -> f32 {
    let At::Along(name) = &plan.at else { return 0.0 };
    plan.clear
        .iter()
        .find(|x| x.0 == *name)
        .map_or(0.0, |x| x.1)
}

// never quite on the line, which may be the edge between an open square and a closed one
fn offset(plan: &RulePlan, space: &Space) -> f32 {
    clearance(plan).max(space.square * 0.001)
}

/// The place `at` along the line and `side` to its side.
fn beside(corners: &[[f32; 2]], at: f32, side: f32) -> [f32; 2] {
    let mut left = at.max(0.0);
    let mut last = corners.first().copied().unwrap_or_default();
    for w in corners.windows(2) {
        let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
        let l = length(d[0], d[1]);
        if l <= 0.0 {
            continue;
        }
        let t = (left / l).min(1.0);
        last = [w[0][0] + d[0] * t - d[1] / l * side, w[0][1] + d[1] * t + d[0] / l * side];
        if left <= l {
            return last;
        }
        left -= l;
    }
    last
}
