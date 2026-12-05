use serde::Serialize;

/// How bloom looks: which pixels glow, how strongly, and how far the glow spreads.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BloomSettings {
    /// Linear luminance (0..1) where the glow starts; it reaches full strength at white.
    pub threshold: f32,
    /// How much of the blurred glow is added back over the frame.
    pub intensity: f32,
    /// Spread of the blur, in half-resolution pixels per tap.
    pub radius: f32,
}
impl Default for BloomSettings {
    fn default() -> Self {
        BloomSettings { threshold: 0.85, intensity: 1.0, radius: 2.0 }
    }
}
