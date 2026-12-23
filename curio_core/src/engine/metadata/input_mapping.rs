use crate::{input::axis_code::AxisCode, ButtonCode};

/// A mapping of inputs for one user, for one scheme when it came from `InputSchemes`
#[derive(Default, Debug, Clone, serde::Serialize, serde::Deserialize, Hash, Eq, PartialEq)]
pub struct InputMapping {
    pub mapping_button: Vec<(String, ButtonCode)>,
    pub mapping_axis: Vec<(String, AxisCode)>,
    /// The scheme these are the keys for; empty for a mapping made in code with `new`.
    #[serde(default)]
    pub scheme: String,
    /// Actions of the scheme this user has no key for. They read as never pressed.
    #[serde(default)]
    pub unassigned: Vec<String>,
}
impl InputMapping {
    pub fn new(button: Vec<(String, ButtonCode)>, axis: Vec<(String, AxisCode)>) -> InputMapping {
        InputMapping {
            mapping_button: button,
            mapping_axis: axis,
            ..InputMapping::default()
        }
    }
}
