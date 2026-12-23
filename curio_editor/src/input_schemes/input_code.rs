use curio_core::{AxisCode, ButtonCode};
use serde::{Deserialize, Serialize};

/// Whatever an action can be assigned: a button for a button action, an axis for an axis action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum InputCode {
    Button(ButtonCode),
    Axis(AxisCode),
}
