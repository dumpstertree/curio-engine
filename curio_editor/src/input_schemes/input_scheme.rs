use serde::{Deserialize, Serialize};

/// A named set of actions, such as "walking" or "menu", that every player supplies keys for.
/// A name is used once per scheme, whether for a button or an axis.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputScheme {
    pub name: String,
    #[serde(default)]
    pub buttons: Vec<String>,
    #[serde(default)]
    pub axes: Vec<String>,
}

impl InputScheme {
    pub fn new(name: &str) -> InputScheme {
        InputScheme { name: name.to_string(), buttons: vec![], axes: vec![] }
    }

    /// Every action, buttons first.
    pub fn actions(&self) -> impl Iterator<Item = &String> {
        self.buttons.iter().chain(self.axes.iter())
    }

    pub fn has(&self, action: &str) -> bool {
        self.actions().any(|x| x == action)
    }
}
