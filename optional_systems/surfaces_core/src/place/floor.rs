use placement_core::Space;

// how long the side of a piece of floor may be, in metres
const LONGEST: f32 = 16.0;

/// A level rectangle of floor.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Floor {
    /// Its corners, as x and z.
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub y: f32,
    /// It goes up and down with the space's heights, over `y`.
    pub rolls: bool,
}

impl Floor {
    pub fn new(min: [f32; 2], max: [f32; 2], y: f32) -> Floor {
        Floor { min, max, y, rolls: false }
    }

    /// A square `side` metres long about `middle`.
    pub fn square(middle: [f32; 3], side: f32) -> Floor {
        let half = side * 0.5;
        Floor::new([middle[0] - half, middle[2] - half], [middle[0] + half, middle[2] + half], middle[1])
    }

    /// The open ground of a space, in as few rectangles as are easily found.
    pub fn of_space(space: &Space) -> Vec<Floor> {
        let (w, d) = (space.width, space.depth);
        let most = ((LONGEST / space.square) as usize).max(1);
        let mut left: Vec<bool> = (0..space.squares()).map(|i| space.is_open(i)).collect();
        let mut out = vec![];
        for v in 0..d {
            for u in 0..w {
                if !left[v * w + u] {
                    continue;
                }
                let wide = (u..w.min(u + most)).take_while(|x| left[v * w + x]).count();
                let deep = (v..d.min(v + most))
                    .take_while(|y| (u..u + wide).all(|x| left[y * w + x]))
                    .count();
                for y in v..v + deep {
                    left[y * w + u..y * w + u + wide].fill(false);
                }
                let at = |i: usize, k: usize| space.origin[i] + k as f32 * space.square;
                out.push(Floor {
                    rolls: space.height.is_some(),
                    ..Floor::new([at(0, u), at(1, v)], [at(0, u + wide), at(1, v + deep)], 0.0)
                });
            }
        }
        out
    }

    pub(crate) fn is_sound(&self) -> bool {
        let all = self.min.iter().chain(&self.max).chain([&self.y]);
        all.clone().all(|x| x.is_finite() && x.abs() < 1e6) && (0..2).all(|i| self.max[i] - self.min[i] > 1e-3 && self.max[i] - self.min[i] < 1e4)
    }
}
