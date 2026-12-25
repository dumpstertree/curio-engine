use serde::Serialize;

/// The scene's one wind, for everything drawn with the vegetation shader.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WindSettings {
    /// The way it blows, in degrees: 0 is toward +z and 90 toward +x.
    pub direction: f32,
    /// How hard it blows: 0 is exactly still, 0.3 a breeze, 1 a storm.
    pub strength: f32,
    /// How fast its gusts travel over the world, in metres a second.
    pub speed: f32,
    /// How far apart its gusts are, in metres.
    pub gust_size: f32,
    /// How much of its strength comes in gusts, from 0, an even push, to 1, still between them.
    pub gust_strength: f32,
}

impl Default for WindSettings {
    fn default() -> WindSettings {
        WindSettings {
            direction: 60.0,
            strength: 0.3,
            speed: 4.0,
            gust_size: 9.0,
            gust_strength: 0.6,
        }
    }
}
