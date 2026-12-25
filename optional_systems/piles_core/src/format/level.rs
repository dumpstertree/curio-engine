/// One detail level: from what distance it is drawn, and how much of the full pile it keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    /// Metres from the camera it takes over at.
    pub from: f32,
    /// Share of the pieces kept: the smallest go first.
    pub keep: f32,
    /// How finely each shape is cut, as a share of the full pile's.
    pub detail: f32,
    pub casts_shadows: bool,
}

impl Level {
    pub fn defaults() -> Vec<Level> {
        [(0.0, 1.0, 1.0), (10.0, 0.6, 0.6), (25.0, 0.3, 0.25)]
            .map(|(from, keep, detail)| Level { from, keep, detail, casts_shadows: true })
            .to_vec()
    }
}
