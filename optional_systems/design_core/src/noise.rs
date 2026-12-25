//! Smooth value noise, for wander, lumps and gaps.
use crate::maths::V3;
use crate::rng::Rng;

pub(crate) fn corner(x: i32, y: i32, z: i32, seed: u64) -> f32 {
    Rng::new(&[seed, x as u32 as u64, y as u32 as u64, z as u32 as u64]).signed()
}

pub(crate) fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// From -1 to 1, changing over a distance of about 1.
pub fn noise(p: V3, seed: u64) -> f32 {
    let base = p.map(|x| x.floor());
    let f = [0, 1, 2].map(|i| smooth(p[i] - base[i]));
    let [x, y, z] = base.map(|x| x as i32);
    let mut value = 0.0;
    for dz in 0..2 {
        for dy in 0..2 {
            for dx in 0..2 {
                let w = (if dx == 1 { f[0] } else { 1.0 - f[0] }) * (if dy == 1 { f[1] } else { 1.0 - f[1] }) * (if dz == 1 { f[2] } else { 1.0 - f[2] });
                // on a flat floor half the corners weigh nothing
                if w == 0.0 {
                    continue;
                }
                value += w * corner(x + dx, y + dy, z + dz, seed);
            }
        }
    }
    value
}

/// Three noises, as a direction to stray in.
pub fn noise3(p: V3, seed: u64) -> V3 {
    [noise(p, seed), noise(p, seed ^ 0x51), noise(p, seed ^ 0xa3)]
}
