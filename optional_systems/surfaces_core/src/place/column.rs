use crate::{Band, Spot};

/// A column standing free, whose side is unrolled, made like a wall and wrapped round it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Column {
    /// Where its axis meets the floor.
    pub foot: [f32; 3],
    /// The corners of its outline, as x and z from its axis, in turn. A design is laid out along the length of this.
    pub outline: Vec<[f32; 2]>,
    /// From the bottom up; the outline is scaled along each.
    pub bands: Vec<Band>,
    /// How little light it gets, from 0 to 1.
    pub shade: f32,
    /// Metres round it from the first corner, and up it.
    pub spots: Vec<Spot>,
}

impl Column {
    /// A plain one with `sides` sides.
    pub fn round(foot: [f32; 3], radius: f32, height: f32, sides: u32) -> Column {
        let sides = sides.clamp(3, 256);
        Column {
            foot,
            outline: (0..sides)
                .map(|k| (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos())
                .map(|(s, c)| [c * radius, s * radius])
                .collect(),
            bands: vec![Band { y: [0.0, height], scale: [1.0; 2] }],
            shade: 0.0,
            spots: vec![],
        }
    }

    pub fn height(&self) -> f32 {
        self.bands.iter().map(|x| x.y[1]).fold(0.0, f32::max)
    }

    pub fn girth(&self) -> f32 {
        let n = self.outline.len();
        (0..n)
            .map(|i| {
                let (a, b) = (self.outline[i], self.outline[(i + 1) % n]);
                (b[0] - a[0]).hypot(b[1] - a[1])
            })
            .sum()
    }

    pub(crate) fn is_sound(&self) -> bool {
        let finite = |x: &f32| x.is_finite() && x.abs() < 1e6;
        self.foot.iter().all(finite)
            && self.outline.len() >= 3
            && self.outline.iter().flatten().all(finite)
            && self
                .bands
                .iter()
                .all(|x| x.y.iter().chain(&x.scale).all(finite) && x.y[1] > x.y[0] && x.y[0] >= 0.0)
            && self.height() > 1e-3
            && self.height() < 1e4
            && self.girth() > 1e-3
            && self.girth() < 1e4
    }

    /// Its outline in the order that has its outside in front when it runs from left to right, as a face does.
    pub(crate) fn turned(&self) -> Column {
        let mut out = self.clone();
        let n = self.outline.len();
        let area: f32 = (0..n)
            .map(|i| {
                let (a, b) = (self.outline[i], self.outline[(i + 1) % n]);
                a[0] * b[1] - a[1] * b[0]
            })
            .sum();
        if area > 0.0 {
            // the first corner stays first
            out.outline[1..].reverse();
        }
        out
    }
}
