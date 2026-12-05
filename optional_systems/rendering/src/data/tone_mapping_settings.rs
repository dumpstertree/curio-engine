use crate::ToneMappingOperator;
use serde::Serialize;

/// How the frame is exposed and which curve brings it back into range.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ToneMappingSettings {
    pub operator: ToneMappingOperator,
    /// Exposure in stops: +1 doubles the light before the curve, -1 halves it.
    pub exposure: f32,
}
impl Default for ToneMappingSettings {
    fn default() -> Self {
        ToneMappingSettings { operator: ToneMappingOperator::Aces, exposure: 0.0 }
    }
}
