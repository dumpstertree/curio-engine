use serde::Serialize;
use std::str::FromStr;

/// How a 3D frame drawn smaller than the output is scaled up to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum UpscaleFilter {
    /// Each frame pixel shows as a hard-edged block; even blocks at a whole-number ratio.
    #[default]
    Nearest,
    /// Blends neighbouring frame pixels, a soft enlargement.
    Linear,
}
impl FromStr for UpscaleFilter {
    type Err = ();
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "nearest" => Ok(UpscaleFilter::Nearest),
            "linear" => Ok(UpscaleFilter::Linear),
            _ => Err(()),
        }
    }
}
