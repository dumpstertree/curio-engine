use serde::{Deserialize, Serialize};

/// Where in a design an asset comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetLink {
    /// `DesignSource::key`
    pub design: String,
    /// The board, frame or image in it.
    pub node: String,
    /// The last fetch did not find it in the design any more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
}
