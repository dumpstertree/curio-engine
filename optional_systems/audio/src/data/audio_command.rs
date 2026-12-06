use crate::{AudioHandle, Sound};
use serde::{Deserialize, Serialize};

/// A request queued in `SysRecordAudio` for the audio system component to carry out. Fades are in seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AudioCommand {
    Play { handle: AudioHandle, sound: Sound },
    Pause { handle: AudioHandle, fade: f32 },
    Resume { handle: AudioHandle, fade: f32 },
    Stop { handle: AudioHandle, fade: f32 },
    SetVolume { handle: AudioHandle, volume: f32, fade: f32 },
}
