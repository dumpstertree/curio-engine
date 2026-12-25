/// What a pattern says at one place.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Followed {
    /// From 0 at its lowest to 1 at its highest.
    pub level: f32,
    /// What a number that follows it is multiplied by.
    pub times: f32,
    /// The way it points, in radians from +z toward +x; none when it does not turn.
    pub way: Option<f32>,
}
