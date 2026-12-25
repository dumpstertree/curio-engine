/// How everything is drawn over one stretch of distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Metres from the eye it takes over at.
    pub from: f32,
    /// How far between `near` and `far` it is: 0 is every element at full size.
    pub away: f32,
    /// How much wider what is left is drawn, to cover as much as there was.
    pub wider: f32,
    /// Nothing is drawn thinner than this, in metres.
    pub thinnest: f32,
}

// the share of the way between `near` and `far` over which an element sinks before it is gone
const SINKS: f32 = 0.3;
/// Less than this share of an element is not worth drawing.
pub const LEAST: f32 = 0.02;

impl Step {
    /// How much of an element of this `rank` still stands, from 1 to 0.
    pub fn left(&self, rank: f32) -> f32 {
        Step::left_at(self.away, rank)
    }

    /// The highest rank of which enough is left to draw.
    pub fn last_rank(&self) -> f32 {
        1.0 - (self.away - SINKS * (1.0 - LEAST)) / (1.0 - SINKS)
    }

    pub(crate) fn left_at(away: f32, rank: f32) -> f32 {
        let gone = SINKS + (1.0 - SINKS) * (1.0 - rank.clamp(0.0, 1.0));
        ((gone - away) / SINKS).clamp(0.0, 1.0)
    }
}
