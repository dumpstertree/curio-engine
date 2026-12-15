use rand::Rng;

use crate::Vector3;

pub struct Random {}
impl Random {
    pub fn guid(_len: usize) -> i32 {
        // rand::rng()
        //     .sample_iter(&rand::distr::Alphanumeric)
        //     .take(len)
        //     .map(char::from)
        //     .collect()
        Self::range_int(0, 999999)
    }
    /// Returns a value in `min_inclusive..max_exclusive`; reversed bounds are swapped, so the lower one is always the inclusive end.
    pub fn range_u8(min_inclusive: u8, max_exclusive: u8) -> u8 {
        if min_inclusive == max_exclusive {
            return min_inclusive;
        }

        let mut rng = rand::rng();

        if min_inclusive < max_exclusive {
            rng.random_range(min_inclusive..max_exclusive)
        } else {
            rng.random_range(max_exclusive..min_inclusive)
        }
    }
    /// Returns a value in `min_inclusive..max_exclusive`; reversed bounds are swapped, so the lower one is always the inclusive end.
    pub fn range_float(min_inclusive: f32, max_exclusive: f32) -> f32 {
        if min_inclusive == max_exclusive {
            return min_inclusive;
        }

        let mut rng = rand::rng();

        if min_inclusive < max_exclusive {
            rng.random_range(min_inclusive..max_exclusive)
        } else {
            rng.random_range(max_exclusive..min_inclusive)
        }
    }
    /// Returns a value in `min_inclusive..max_exclusive`; reversed bounds are swapped, so the lower one is always the inclusive end.
    pub fn range_int(min_inclusive: i32, max_exclusive: i32) -> i32 {
        if min_inclusive == max_exclusive {
            return min_inclusive;
        }

        let mut rng = rand::rng();
        if min_inclusive < max_exclusive {
            rng.random_range(min_inclusive..max_exclusive)
        } else {
            rng.random_range(max_exclusive..min_inclusive)
        }
    }
    pub fn random_u128() -> u128 {
        rand::rng().random()
    }
    pub fn random_bool() -> bool {
        let mut rng = rand::rng();
        rng.random_bool(0.5)
    }
    pub fn direction(use_x: bool, use_y: bool, use_z: bool) -> Vector3 {
        let mut v = Vector3::new(0.0, 0.0, 0.0);
        if use_x {
            v.x = Random::range_float(-1.0, 1.0);
        }
        if use_y {
            v.y = Random::range_float(-1.0, 1.0);
        }
        if use_z {
            v.z = Random::range_float(-1.0, 1.0);
        }

        v.normalize();
        v
    }
}
