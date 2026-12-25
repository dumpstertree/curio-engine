//! The smooth rise and fall patterns and gaps are made of.
use design_core::maths::V3;
use design_core::noise::noise;

/// From -1 to 1, changing over a distance of about 1. Two sizes at two angles, so no square corners show.
pub fn swells(p: V3, seed: u64) -> f32 {
    let wide = [p[0] * 0.8 - p[2] * 0.6, p[1], p[0] * 0.6 + p[2] * 0.8];
    let fine = [p[0] * 2.0 + p[2] * 1.1 + 0.37, p[1] * 2.3, p[2] * 2.0 - p[0] * 1.1 + 0.71];
    // blended corners gather round the middle; this spreads them back over the range
    ((noise(wide, seed) * 0.75 + noise(fine, seed ^ 0x2c1) * 0.25) * 1.8).clamp(-1.0, 1.0)
}
