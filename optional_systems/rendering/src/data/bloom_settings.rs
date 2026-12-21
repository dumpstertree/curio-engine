use serde::Serialize;

/// How bloom looks: which pixels glow, how strongly, and how far the glow spreads.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BloomSettings {
    /// Linear luminance where the glow starts; the frame holds values above 1.0, so 1.0 makes only lights and emissives glow.
    pub threshold: f32,
    /// Width of the soft knee that eases the glow in, as a share of `threshold` (0 is a hard cut).
    pub knee: f32,
    /// How much of the blurred glow is added back over the frame.
    pub intensity: f32,
    /// How far the glow spreads, the same share of the screen at any resolution; each 1.0 doubles it (useful from 1 to 7).
    pub radius: f32,
}
impl Default for BloomSettings {
    fn default() -> Self {
        BloomSettings { threshold: 1.0, knee: 0.5, intensity: 1.0, radius: 2.5 }
    }
}
