use crate::{Effect, ParticleHandle, ParticleState};
use curio_core::{Quaternion, Vector3};
use serde::{Deserialize, Serialize};

/// An effect that has been asked to play and has not finished yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParticlePlayback {
    pub handle: ParticleHandle,
    pub effect: Effect,
    pub state: ParticleState,
    /// World position, kept current for effects that follow a Form; `None` until a followed Form has been placed.
    pub position: Option<Vector3>,
    pub rotation: Quaternion,
    /// Live particles, as of the particle system component's last tick.
    pub live_particles: u32,
}
