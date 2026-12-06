use serde::{Deserialize, Serialize};

/// Names one playing effect. Returned by `play`, and used to pause, resume, stop or clear it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ParticleHandle(pub u64);
