use crate::grow::maths::V3;
use crate::{Curve, PlantFile};

/// The outline a tree is shaped to, in the plant's own space.
#[derive(Debug, Clone, PartialEq)]
pub struct Crown {
    pub outline: String,
    pub drawn: Curve,
    pub height: f32,
    pub width: f32,
    pub base: f32,
    pub lean: [f32; 2],
    pub how: String,
    pub strength: f32,
    pub hollow: f32,
    pub gaps: f32,
}

impl Crown {
    pub fn new(plant: &PlantFile, height: f32, width: f32, base: f32) -> Crown {
        let lean = match plant.get("crown.lean") {
            crate::Setting::Numbers(x) if x.len() == 2 => [x[0], x[1]],
            _ => [0.0, 0.0],
        };
        let drawn = match plant.get("crown.drawn") {
            crate::Setting::Curve(x) => x,
            _ => Curve::flat(),
        };
        Crown {
            outline: plant.text("crown.outline"),
            drawn,
            height: height.max(0.1),
            width: width.max(0.1),
            base: base.max(0.0),
            lean,
            how: plant.text("crown.how"),
            strength: plant.number("crown.strength"),
            hollow: plant.number("crown.hollow"),
            gaps: plant.number("crown.gaps"),
        }
    }

    pub fn is_on(&self) -> bool {
        self.outline != "none" && self.strength > 0.0
    }

    /// Its width at a share `u` of its height, as a share of `width`.
    pub fn profile(&self, u: f32) -> f32 {
        let u = u.clamp(0.0, 1.0);
        let round = (1.0 - (2.0 * u - 1.0).powi(2)).max(0.0).sqrt();
        match self.outline.as_str() {
            "round" | "windswept" => round,
            "egg" => (round * (1.15 - 0.45 * u)).min(1.0),
            "cone" => ((1.0 - u) * 1.1).min(1.0) * (u * 8.0).min(1.0),
            "column" => (1.0 - (2.0 * u - 1.0).powi(8)).max(0.0).sqrt() * 0.6,
            "umbrella" => (u.sqrt() * (1.0 - u.powi(6))).max(0.0) * 1.15,
            "weeping" => (1.0 - ((u - 0.35) / 0.65).powi(2)).max(0.0).sqrt(),
            "drawn" => self.drawn.at(u).max(0.0),
            _ => 1.0,
        }
    }

    /// Where its middle is at height `y`.
    pub fn axis(&self, y: f32) -> [f32; 2] {
        let u = ((y - self.base) / self.height).clamp(0.0, 1.0);
        let swept = if self.outline == "windswept" { self.width * 0.35 * u } else { 0.0 };
        [self.lean[0] + swept, self.lean[1]]
    }

    /// How far out `p` is: below 1 inside the outline, 0 on its middle line.
    pub fn excess(&self, p: V3) -> f32 {
        let u = (p[1] - self.base) / self.height;
        let [ax, az] = self.axis(p[1]);
        let out = ((p[0] - ax).powi(2) + (p[2] - az).powi(2)).sqrt();
        let radius = (self.width * 0.5 * self.profile(u)).max(1e-3);
        let beyond = if u < 0.0 {
            -u * self.height
        } else if u > 1.0 {
            (u - 1.0) * self.height
        } else {
            0.0
        };
        out / radius + beyond / (self.height * 0.15)
    }

    /// The middle of the crown.
    pub fn centre(&self) -> V3 {
        let y = self.base + self.height * 0.5;
        let [x, z] = self.axis(y);
        [x, y, z]
    }
}
