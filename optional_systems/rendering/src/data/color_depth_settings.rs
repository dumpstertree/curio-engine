use serde::Serialize;

/// How the tone-mapped 3D frame is cut to a few colour levels per channel, with an ordered (4x4 Bayer) dither breaking up the bands.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ColorDepthSettings {
    /// Values each channel can take, from 2 to 256; 32 is 5 bits per channel, like a PS1.
    pub levels: u32,
    /// How far the dither pushes a value toward the next level, 0 plain bands to 1 a full ordered pattern.
    pub dither_strength: f32,
    /// Side of one dither cell in render pixels, at least 1, so the pattern can match the pixel blocks of a small frame.
    pub dither_scale: u32,
}
impl Default for ColorDepthSettings {
    fn default() -> Self {
        ColorDepthSettings { levels: 32, dither_strength: 1.0, dither_scale: 1 }
    }
}
