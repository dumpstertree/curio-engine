use crate::input::input_code::InputCode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One player's keys: scheme name, then action name, then what they press for it.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputPlayer {
    pub name: String,
    #[serde(default)]
    pub keys: BTreeMap<String, BTreeMap<String, InputCode>>,
}

impl InputPlayer {
    pub fn new(name: &str) -> InputPlayer {
        InputPlayer { name: name.to_string(), keys: BTreeMap::new() }
    }

    pub fn key(&self, scheme: &str, action: &str) -> Option<InputCode> {
        self.keys.get(scheme)?.get(action).copied()
    }

    /// Assign `code`, or clear the action with None.
    pub fn set_key(&mut self, scheme: &str, action: &str, code: Option<InputCode>) {
        let keys = self.keys.entry(scheme.to_string()).or_default();
        match code {
            Some(code) => keys.insert(action.to_string(), code),
            None => keys.remove(action),
        };
    }
}
