use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleBlend {
    /// Blends by alpha; drawn back to front (smoke, dust).
    #[default]
    Alpha,
    /// Adds light; order does not matter (fire, sparks, magic).
    Additive,
}
