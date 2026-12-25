/// The sizes of one element, before distance thins it. Lengths are in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Form {
    Strand {
        height: f32,
        width: f32,
        bend: f32,
        curl: f32,
        /// How far its flat side is turned from the way it bends, in radians.
        facing: f32,
    },
    Card {
        size: f32,
        upright: f32,
    },
    Chip {
        size: f32,
        long: f32,
        thick: f32,
        /// Radians from lying flat; past a quarter turn its underside shows.
        tilt: f32,
    },
    Model {
        size: f32,
        tilt: f32,
        /// Which of the layer's models.
        which: u16,
    },
}

impl Form {
    /// How far it reaches from its root.
    pub fn size(&self) -> f32 {
        match self {
            Form::Strand { height, .. } => *height,
            Form::Card { size, .. } | Form::Chip { size, .. } | Form::Model { size, .. } => *size,
        }
    }
}
