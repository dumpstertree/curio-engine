use serde::Serialize;
use std::str::FromStr;

/// The curve that maps exposed scene colour into the displayable 0..1 range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum ToneMappingOperator {
    /// Exposure only; anything over white is clipped.
    None,
    Reinhard,
    /// The Narkowicz fit of the ACES filmic curve.
    #[default]
    Aces,
}
impl ToneMappingOperator {
    /// The index the post process shader switches on.
    pub fn index(self) -> u32 {
        match self {
            ToneMappingOperator::None => 0,
            ToneMappingOperator::Reinhard => 1,
            ToneMappingOperator::Aces => 2,
        }
    }
}
impl FromStr for ToneMappingOperator {
    type Err = ();
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "none" => Ok(ToneMappingOperator::None),
            "reinhard" => Ok(ToneMappingOperator::Reinhard),
            "aces" => Ok(ToneMappingOperator::Aces),
            _ => Err(()),
        }
    }
}
