use crate::Colour;
use std::sync::Arc;

/// Asks something else, such as the surface a cover stands on, for the ground's own colour at x and z.
#[derive(Clone)]
pub struct GroundColour {
    ask: Arc<dyn Fn([f32; 2]) -> Colour + Send + Sync>,
}

impl GroundColour {
    pub fn new(ask: impl Fn([f32; 2]) -> Colour + Send + Sync + 'static) -> GroundColour {
        GroundColour { ask: Arc::new(ask) }
    }

    pub fn at(&self, at: [f32; 2]) -> Colour {
        (self.ask)(at)
    }
}

impl std::fmt::Debug for GroundColour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GroundColour")
    }
}
