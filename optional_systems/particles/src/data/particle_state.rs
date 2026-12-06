use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParticleState {
    Playing,
    Paused,
    /// No longer emitting; finishes once its last particle dies.
    Stopping,
    /// Done, cleared, or never existed. A finished effect cannot be resumed.
    #[default]
    Finished,
}
