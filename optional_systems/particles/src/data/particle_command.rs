use crate::ParticleHandle;
use serde::{Deserialize, Serialize};

/// A one-off request queued in `SysRecordParticles` for the particle system component to carry out on its next tick.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ParticleCommand {
    /// Emits `count` particles at once, on top of the effect's own rate and bursts.
    Burst { handle: ParticleHandle, count: u32 },
}
