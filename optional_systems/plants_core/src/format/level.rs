/// One detail level: from what distance it is drawn, and how much of the full plant it keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    /// Metres from the camera it takes over at.
    pub from: f32,
    /// Share of leaves kept; those left grow to cover for the rest.
    pub leaves: f32,
    /// Stems thinner than this, in metres, are left out.
    pub skip_under: f32,
    /// Share of the stem sides kept.
    pub sides: f32,
    pub casts_shadows: bool,
}

impl Level {
    pub fn defaults() -> Vec<Level> {
        vec![
            Level {
                from: 0.0,
                leaves: 1.0,
                skip_under: 0.0,
                sides: 1.0,
                casts_shadows: true,
            },
            Level {
                from: 12.0,
                leaves: 0.5,
                skip_under: 0.03,
                sides: 0.7,
                casts_shadows: true,
            },
            Level {
                from: 30.0,
                leaves: 0.2,
                skip_under: 0.08,
                sides: 0.5,
                casts_shadows: true,
            },
        ]
    }
}
