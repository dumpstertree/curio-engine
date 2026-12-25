use crate::{End, Skin, Spot};
use placement_core::Space;
use std::sync::Arc;

/// One flat face of a wall, seen from the room before it.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// The foot of its left end.
    pub foot: [f32; 3],
    /// The way it runs from left to right, as x and z. It looks a quarter turn from that: a face that runs along +x looks
    /// along +z.
    pub along: [f32; 2],
    pub width: f32,
    pub height: f32,
    /// What its left and right ends meet.
    pub ends: [End; 2],
    /// How little light it gets, from 0 to 1.
    pub shade: f32,
    pub spots: Vec<Spot>,
    /// The wall's own front; none is flat.
    pub skin: Option<Arc<Skin>>,
}

impl Face {
    pub fn new(foot: [f32; 3], along: [f32; 2], width: f32, height: f32) -> Face {
        Face {
            foot,
            along,
            width,
            height,
            ends: [End::Runs; 2],
            shade: 0.0,
            spots: vec![],
            skin: None,
        }
    }

    /// The way it looks, as x and z.
    pub fn out(&self) -> [f32; 2] {
        [-self.along[1], self.along[0]]
    }

    /// The place `along` metres from its left end, `up` from its foot and `out` in front.
    pub fn place(&self, along: f32, up: f32, out: f32) -> [f32; 3] {
        let o = self.out();
        [self.foot[0] + self.along[0] * along + o[0] * out, self.foot[1] + up, self.foot[2] + self.along[1] * along + o[1] * out]
    }

    pub(crate) fn is_sound(&self) -> bool {
        self.foot.iter().all(|x| x.is_finite() && x.abs() < 1e6)
            && (self.along[0].hypot(self.along[1]) - 1.0).abs() < 1e-2
            && [self.width, self.height]
                .iter()
                .all(|x| *x > 1e-3 && *x < 1e4)
    }

    /// A wall `height` high along every side of the open ground that meets closed ground or the space's end.
    pub fn round_space(space: &Space, height: f32) -> Vec<Face> {
        let (w, d) = (space.width as i64, space.depth as i64);
        let open = |u: i64, v: i64| u >= 0 && v >= 0 && u < w && v < d && space.is_open((v * w + u) as usize);
        let mut out = vec![];
        // the way each wall runs, seen from the open square in front of it, and the corner of that square it starts at
        for (a, from) in [([1, 0], [0, 0]), ([0, 1], [1, 0]), ([-1, 0], [1, 1]), ([0, -1], [0, 1])] {
            // the way it looks
            let o = [-a[1], a[0]];
            let is_wall = |u: i64, v: i64| open(u, v) && !open(u - o[0], v - o[1]);
            for v in 0..d {
                for u in 0..w {
                    if !is_wall(u, v) || is_wall(u - a[0], v - a[1]) {
                        continue;
                    }
                    let mut long = 1;
                    while is_wall(u + a[0] * long, v + a[1] * long) {
                        long += 1;
                    }
                    // ahead of an end it is closed in front, or open behind the wall as well
                    let end = |u: i64, v: i64| if open(u, v) { End::Turns } else { End::Corner };
                    let at = [space.origin[0] + (u + from[0]) as f32 * space.square, space.origin[1] + (v + from[1]) as f32 * space.square];
                    let low = (0..long)
                        .map(|k| space.height_at(space.centre(((v + a[1] * k) * w + u + a[0] * k) as usize)))
                        .fold(f32::MAX, f32::min);
                    out.push(Face {
                        ends: [end(u - a[0], v - a[1]), end(u + a[0] * long, v + a[1] * long)],
                        ..Face::new([at[0], low, at[1]], a.map(|x| x as f32), long as f32 * space.square, height)
                    });
                }
            }
        }
        out
    }
}
