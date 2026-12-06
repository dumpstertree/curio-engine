use crate::{AudioHandle, AudioState, Sound};
use curio_core::Vector3;
use serde::{Deserialize, Serialize};

/// A sound that has been asked to play and has not stopped yet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioVoice {
    pub handle: AudioHandle,
    pub sound: Sound,
    pub state: AudioState,
    /// World position for a 3D sound, kept current for sounds that follow a Form.
    pub position: Option<Vector3>,
}
