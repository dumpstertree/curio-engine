use crate::maths::{V3, floor};
use crate::noise::{corner, smooth};

// cells kept: enough for a row of a picture to find again those the row before it went through
const KEPT: usize = 16;

/// `noise` for many places near each other: it keeps the corners it last worked out, and gives the same values but for
/// rounding.
#[derive(Debug, Clone)]
pub struct Lattice {
    cells: [([i32; 3], u64, bool); KEPT],
    corners: [[f32; 8]; KEPT],
}

impl Default for Lattice {
    fn default() -> Lattice {
        Lattice {
            cells: [([0; 3], 0, false); KEPT],
            corners: [[0.0; 8]; KEPT],
        }
    }
}

impl Lattice {
    /// From -1 to 1, changing over a distance of about 1.
    #[inline]
    pub fn noise(&mut self, p: V3, seed: u64) -> f32 {
        let cell = p.map(floor);
        let [x, y, z] = cell;
        let i = (x
            .wrapping_add(y.wrapping_mul(5))
            .wrapping_add(z.wrapping_mul(11)) as usize)
            % KEPT;
        if self.cells[i] != (cell, seed, true) {
            self.corners[i] = std::array::from_fn(|i| corner(x.wrapping_add(i as i32 & 1), y.wrapping_add(i as i32 >> 1 & 1), z.wrapping_add(i as i32 >> 2), seed));
            self.cells[i] = (cell, seed, true);
        }
        let [a, b, c] = [0, 1, 2].map(|i| smooth((p[i] - cell[i] as f32).clamp(0.0, 1.0)));
        let k = &self.corners[i];
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let sheet = |i: usize| mix(mix(k[i], k[i + 1], a), mix(k[i + 2], k[i + 3], a), b);
        mix(sheet(0), sheet(4), c)
    }
}
