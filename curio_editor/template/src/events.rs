use impulse::{curio_impulse, curio_ui_event};
use serde::{Deserialize, Serialize};

/// What habits can tell each other. Add variants as the game needs them.
#[curio_impulse]
#[derive(Debug, Serialize, Deserialize)]
pub enum GameEvents {
    Started {},
}

impl std::fmt::Display for GameEvents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

/// What the ui can tell habits.
#[curio_ui_event]
pub enum UiEvents {}
