use serde::{Deserialize, Serialize};

/// Names one playing sound. Returned by `play`, and used to pause, resume or stop it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AudioHandle(pub u64);
