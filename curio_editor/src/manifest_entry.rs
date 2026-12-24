use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub id: i16,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub uri: String,
}
