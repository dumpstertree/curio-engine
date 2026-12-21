use serde::Serialize;
use std::str::FromStr;

/// The size fog scattering starts its blur at: smaller is cheaper, and the blur is wide enough that it rarely shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum FogScatteringResolution {
    /// Half the frame's width and height.
    Half,
    /// A quarter of the frame's width and height, about a quarter of the cost of `Half` before the blur levels both share.
    #[default]
    Quarter,
}
impl FromStr for FogScatteringResolution {
    type Err = ();
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "half" => Ok(FogScatteringResolution::Half),
            "quarter" => Ok(FogScatteringResolution::Quarter),
            _ => Err(()),
        }
    }
}
