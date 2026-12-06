use serde::{Deserialize, Serialize};

/// A named volume control that sounds can play through, such as `music` or `sfx`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioBus {
    pub name: String,
    pub volume: f32,
    pub muted: bool,
}
impl AudioBus {
    pub fn new(name: &str) -> AudioBus {
        AudioBus { name: name.to_string(), volume: 1.0, muted: false }
    }
}
