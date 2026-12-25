use crate::ground::land::Land;
use crate::grow::followed::Followed;
use crate::grow::swells::swells;
use crate::{Curve, Fix, PartFile, Setting};
use design_core::maths::{V3, mul};
use design_core::rng::{Rng, hash};
use std::sync::Arc;

/// A pattern, ready to be read anywhere.
#[derive(Debug, Clone)]
pub struct PatternPlan {
    size: f32,
    from: f32,
    to: f32,
    // none leaves it as it is
    curve: Option<Curve>,
    heading: f32,
    turn: f32,
    paint: Option<Arc<Vec<f32>>>,
    seed: u64,
}

impl PatternPlan {
    pub fn new(file: &PartFile, land: &Land, seed: u64, fixes: &mut Vec<Fix>) -> PatternPlan {
        let curve = match file.get("curve") {
            Setting::Curve(x) if x.points != [[0.0, 0.0], [1.0, 1.0]] && !x.points.is_empty() => Some(x),
            _ => None,
        };
        let name = file.text("paint");
        let paint = land.map(&name);
        if !name.is_empty() && paint.is_none() {
            fixes.push(Fix::new(&format!("fields/{}/paint", file.id), format!("the ground has no map `{name}`; nothing is laid over it")));
        }
        PatternPlan {
            size: file.number("size").max(0.01),
            from: file.number("from"),
            to: file.number("to"),
            curve,
            heading: file.number("heading"),
            turn: file.number("turn"),
            paint,
            seed: Rng::new(&[seed, hash(&file.id), file.number("reseed") as u64]).next(),
        }
    }

    pub fn turns(&self) -> bool {
        self.turn > 0.0
    }

    /// The most it multiplies anything by.
    pub fn highest(&self) -> f32 {
        self.from.max(self.to)
    }

    /// `place` is where the pattern is read, `at` where on the ground that is.
    pub fn read(&self, land: &Land, place: V3, at: [f32; 2]) -> Followed {
        let p = mul(place, 1.0 / self.size);
        let mut level = 0.5 + swells(p, self.seed) * 0.5;
        if let Some(map) = &self.paint {
            level += land.sample(map, at) * 2.0 - 1.0;
        }
        level = level.clamp(0.0, 1.0);
        if let Some(curve) = &self.curve {
            level = curve.at(level).clamp(0.0, 1.0);
        }
        let way = self.turns().then(|| {
            let swing = swells(p, self.seed ^ 0x7a);
            (self.heading + self.turn * swing).to_radians()
        });
        Followed {
            level,
            times: self.from + (self.to - self.from) * level,
            way,
        }
    }
}
