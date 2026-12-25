use crate::Picture;
use crate::make::spot_plan::SpotPlan;
use crate::make::stand::Stand;
use design_core::maths::{V3, add, cross, dot, mul, sub};
use std::sync::Arc;

/// A mark at one of its spots.
#[derive(Debug, Clone)]
pub struct MarkPlan {
    pub spot: SpotPlan,
    // half its width and height, in metres
    half: [f32; 2],
    picture: Arc<Picture>,
}

impl MarkPlan {
    /// `width` metres wide, `offset` from the spot and turned about its middle.
    pub fn new(spot: &SpotPlan, picture: Arc<Picture>, width: f32, offset: [f32; 2], degrees: f32) -> MarkPlan {
        let (s, c) = degrees.to_radians().sin_cos();
        let of = |x: f32, y: f32| add(mul(spot.right, x), mul(spot.down, y));
        let tall = width * picture.height as f32 / picture.width.max(1) as f32;
        MarkPlan {
            spot: SpotPlan {
                place: add(spot.place, of(offset[0], offset[1])),
                right: of(c, s),
                down: of(-s, c),
                column: spot
                    .column
                    .map(|(i, [round, up])| (i, [round + offset[0], up - offset[1]])),
            },
            half: [width * 0.5, tall * 0.5],
            picture,
        }
    }

    /// Metres from its middle to a corner.
    pub fn reach(&self) -> f32 {
        self.half[0].hypot(self.half[1])
    }

    /// Its four corners from the left top one round, in the world.
    pub fn corners(&self) -> [V3; 4] {
        let [w, h] = self.half;
        [[-w, -h], [w, -h], [w, h], [-w, h]].map(|[x, y]| add(self.spot.place, add(mul(self.spot.right, x), mul(self.spot.down, y))))
    }

    // the colour at metres from its middle, 0 outside it
    fn sample(&self, at: [f32; 2]) -> [f32; 4] {
        let uv = [0, 1].map(|i| at[i] / (self.half[i] * 2.0) + 0.5);
        if uv.iter().any(|x| !(0.0..1.0).contains(x)) {
            return [0.0; 4];
        }
        self.picture.sample(uv).map(|x| x as f32 / 255.0)
    }

    /// Its colour and how much of the texel it takes, for a texel `texel` metres wide.
    pub fn at(&self, stand: &Stand, column: Option<usize>, texel: f32) -> Option<([f32; 3], f32)> {
        let reach = self.reach() + texel;
        let (x, y) = match (self.spot.column, column) {
            (Some((a, [round, up])), Some(b)) if a == b => {
                // turned as on a flat sheet
                let d = [stand.along - round, up - stand.up];
                let flat = |v: V3, w: V3| dot(v, w);
                let (right, down) = (self.spot.right, self.spot.down);
                // its own unturned axes, from how it was turned
                let across = cross([0.0, -1.0, 0.0], cross(right, down));
                let (c, s) = (flat(right, across), -right[1]);
                (d[0] * c + d[1] * s, d[1] * c - d[0] * s)
            }
            (None, None) => {
                let d = sub(stand.place, self.spot.place);
                if dot(d, cross(self.spot.right, self.spot.down)).abs() > 0.1 {
                    return None;
                }
                (dot(d, self.spot.right), dot(d, self.spot.down))
            }
            _ => return None,
        };
        if x.abs() > reach || y.abs() > reach {
            return None;
        }
        // a few looks over the texel, so a fine picture is not picked apart
        const N: usize = 3;
        let mut sum = [0.0f32; 4];
        for i in 0..N * N {
            let on = |k: usize| ((k as f32 + 0.5) / N as f32 - 0.5) * texel;
            let c = self.sample([x + on(i % N), y + on(i / N)]);
            (0..3).for_each(|k| sum[k] += c[k] * c[3]);
            sum[3] += c[3];
        }
        (sum[3] > 1e-3).then(|| ([0, 1, 2].map(|k| sum[k] / sum[3]), sum[3] / (N * N) as f32))
    }
}
