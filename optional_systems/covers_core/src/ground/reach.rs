use placement_core::{Shape, Space};

/// Which squares lie within some distance of something, so the exact distance is worked out on those alone.
#[derive(Debug, Clone)]
pub struct Reach {
    near: Vec<bool>,
}

impl Reach {
    /// The squares within `distance` of one that is not open, or of the space's side.
    pub fn of_closed(space: &Space, distance: f32) -> Reach {
        let r = (distance / space.square).ceil() as usize + 1;
        let (w, d) = (space.width, space.depth);
        // along the rows, then the columns: how far the last closed one is
        let spread = |from: &[bool], count: usize, step: usize, start: usize, out: &mut [bool]| {
            for back in [false, true] {
                // past the side is closed
                let mut since = 0;
                for k in 0..count {
                    let i = start + step * if back { count - 1 - k } else { k };
                    since = if from[i] { 0 } else { since + 1 };
                    out[i] |= since <= r;
                }
            }
        };
        let closed: Vec<bool> = (0..space.squares()).map(|i| !space.is_open(i)).collect();
        let mut rows = vec![false; closed.len()];
        (0..d).for_each(|v| spread(&closed, w, 1, v * w, &mut rows));
        let mut near = rows.clone();
        (0..w).for_each(|u| spread(&rows, d, w, u, &mut near));
        Reach { near }
    }

    /// The squares that may lie within `distance` of `shape`.
    pub fn of_shape(space: &Space, shape: &Shape, distance: f32) -> Reach {
        let mut near = vec![false; space.squares()];
        let mut mark = |corners: &mut dyn Iterator<Item = [f32; 2]>, more: f32| {
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for p in corners {
                for i in 0..2 {
                    lo[i] = lo[i].min(p[i] - more);
                    hi[i] = hi[i].max(p[i] + more);
                }
            }
            let square = |x: f32, i: usize, count: usize| (((x - space.origin[i]) / space.square).floor().max(0.0) as usize).min(count);
            for v in square(lo[1], 1, space.depth)..(square(hi[1], 1, space.depth) + 1).min(space.depth) {
                for u in square(lo[0], 0, space.width)..(square(hi[0], 0, space.width) + 1).min(space.width) {
                    near[v * space.width + u] = true;
                }
            }
        };
        for p in &shape.points {
            mark(&mut [[p[0], p[1]]].into_iter(), p[2] + distance);
        }
        for line in &shape.lines {
            line.windows(2)
                .for_each(|x| mark(&mut x.iter().copied(), distance));
        }
        for area in &shape.areas {
            mark(&mut area.iter().copied(), distance);
        }
        Reach { near }
    }

    pub fn has(&self, square: usize) -> bool {
        self.near.get(square).copied().unwrap_or(false)
    }
}
