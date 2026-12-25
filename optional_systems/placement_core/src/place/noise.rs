//! Smooth patches.
use crate::Space;
use crate::maths::{lerp, smooth};
use crate::place::rng::Rng;

fn layer(x: f32, z: f32, seed: u64) -> f32 {
    let (bx, bz) = (x.floor(), z.floor());
    let corner = |dx: i64, dz: i64| Rng::new(&[seed, (bx as i64 + dx) as u64, (bz as i64 + dz) as u64]).unit();
    let (fx, fz) = (smooth(x - bx), smooth(z - bz));
    lerp(lerp(corner(0, 0), corner(1, 0), fx), lerp(corner(0, 1), corner(1, 1), fx), fz)
}

/// From 0 to 1, changing over a distance of about 1.
pub fn noise(x: f32, z: f32, seed: u64) -> f32 {
    let v = layer(x, z, seed) * 0.7 + layer(x * 2.0 + 0.5, z * 2.0 + 0.5, seed ^ 0x51) * 0.3;
    // blended corners gather round the middle; spread them back over the range
    ((v - 0.5) * 1.6 + 0.5).clamp(0.0, 1.0)
}

/// Patches about `size` across, for every square of `space`.
pub fn noise_map(space: &Space, size: f32, seed: u64) -> Vec<f32> {
    (0..space.squares())
        .map(|i| {
            let [x, z] = space.centre(i);
            noise(x / size, z / size, seed)
        })
        .collect()
}
