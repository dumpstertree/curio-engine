use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioState {
    Playing,
    Paused,
    /// Finished, stopped, or never existed. A stopped sound cannot be resumed.
    #[default]
    Stopped,
}
