use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticleSpace {
    /// Particles stay where they were emitted when the effect moves (smoke trails).
    #[default]
    World,
    /// Particles move and turn with the effect (a glow around a held torch).
    Local,
}
