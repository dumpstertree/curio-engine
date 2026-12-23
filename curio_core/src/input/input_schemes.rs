use crate::input::{input_code::InputCode, input_player::InputPlayer, input_scheme::InputScheme};
use crate::{Curio, InputMapping, Severity};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A game's input file (`input.manifest`): the schemes, and the players who assign keys to them.
/// The editor's Input tab writes it; a game embeds it with `InputSchemes::load(include_str!("../input.manifest"))`.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputSchemes {
    #[serde(default)]
    pub schemes: Vec<InputScheme>,
    #[serde(default)]
    pub players: Vec<InputPlayer>,
}

// impl - reading and writing
impl InputSchemes {
    pub const FILE_NAME: &'static str = "input.manifest";

    /// Read the file's text. A name used twice is an error, since the second one could never be reached.
    pub fn parse(text: &str) -> Result<InputSchemes, String> {
        if text.trim().is_empty() {
            return Ok(InputSchemes::default());
        }
        let schemes: InputSchemes = serde_yaml::from_str(text).map_err(|e| e.to_string())?;
        if let Some(name) = repeated(schemes.schemes.iter().map(|x| &x.name)) {
            return Err(format!("two schemes are named '{}'", name));
        }
        if let Some(name) = repeated(schemes.players.iter().map(|x| &x.name)) {
            return Err(format!("two players are named '{}'", name));
        }
        for scheme in &schemes.schemes {
            if let Some(name) = repeated(scheme.actions()) {
                return Err(format!("scheme '{}' has two actions named '{}'", scheme.name, name));
            }
        }
        Ok(schemes)
    }

    /// `parse` for a game's start: a broken file is logged as an error, and the game runs without any keys.
    pub fn load(text: &str) -> InputSchemes {
        InputSchemes::parse(text).unwrap_or_else(|error| {
            Curio::log(Severity::Error, &format!("{} could not be read, so no player has any keys: {}", InputSchemes::FILE_NAME, error));
            InputSchemes::default()
        })
    }

    pub fn to_text(&self) -> Result<String, String> {
        serde_yaml::to_string(self).map_err(|e| e.to_string())
    }
}

// impl - playing
impl InputSchemes {
    /// What a `Seat` needs for `player` (an index into `players`): one named mapping per scheme, in the file's order.
    pub fn mappings_for(&self, player: usize) -> Vec<InputMapping> {
        let Some(player) = self.players.get(player) else {
            return vec![];
        };
        self.schemes
            .iter()
            .map(|scheme| {
                let mut mapping = InputMapping { scheme: scheme.name.clone(), ..InputMapping::default() };
                for action in &scheme.buttons {
                    match player.key(&scheme.name, action) {
                        Some(InputCode::Button(code)) => mapping.mapping_button.push((action.clone(), code)),
                        _ => mapping.unassigned.push(action.clone()),
                    }
                }
                for action in &scheme.axes {
                    match player.key(&scheme.name, action) {
                        Some(InputCode::Axis(code)) => mapping.mapping_axis.push((action.clone(), code)),
                        _ => mapping.unassigned.push(action.clone()),
                    }
                }
                mapping
            })
            .collect()
    }
}

// impl - editing. Keys are stored by name, so a rename or a removal has to reach every player
impl InputSchemes {
    /// False, changing nothing, when `to` is empty or taken.
    pub fn rename_scheme(&mut self, from: &str, to: &str) -> bool {
        if to.is_empty() || self.schemes.iter().any(|x| x.name == to) {
            return false;
        }
        let Some(scheme) = self.schemes.iter_mut().find(|x| x.name == from) else {
            return false;
        };
        scheme.name = to.to_string();
        for player in &mut self.players {
            // keys left behind by a hand-made edit must not turn up under the new name
            player.keys.remove(to);
            if let Some(keys) = player.keys.remove(from) {
                player.keys.insert(to.to_string(), keys);
            }
        }
        true
    }

    pub fn remove_scheme(&mut self, name: &str) {
        self.schemes.retain(|x| x.name != name);
        for player in &mut self.players {
            player.keys.remove(name);
        }
    }

    /// False, changing nothing, when `to` is empty or taken in that scheme.
    pub fn rename_action(&mut self, scheme: &str, from: &str, to: &str) -> bool {
        let Some(found) = self.schemes.iter_mut().find(|x| x.name == scheme) else {
            return false;
        };
        if to.is_empty() || found.has(to) {
            return false;
        }
        let Some(action) = found
            .buttons
            .iter_mut()
            .chain(found.axes.iter_mut())
            .find(|x| *x == from)
        else {
            return false;
        };
        *action = to.to_string();
        for player in &mut self.players {
            let code = player.key(scheme, from);
            player.set_key(scheme, from, None);
            player.set_key(scheme, to, code);
        }
        true
    }

    pub fn remove_action(&mut self, scheme: &str, action: &str) {
        if let Some(found) = self.schemes.iter_mut().find(|x| x.name == scheme) {
            found.buttons.retain(|x| x != action);
            found.axes.retain(|x| x != action);
        }
        for player in &mut self.players {
            player.set_key(scheme, action, None);
        }
    }

    /// Every (player index, action) of `scheme` that `code` is assigned to.
    pub fn uses(&self, scheme: &str, code: InputCode) -> Vec<(usize, &str)> {
        let Some(scheme) = self.schemes.iter().find(|x| x.name == scheme) else {
            return vec![];
        };
        let mut uses = vec![];
        for (index, player) in self.players.iter().enumerate() {
            for action in scheme.actions() {
                if player.key(&scheme.name, action) == Some(code) {
                    uses.push((index, action.as_str()));
                }
            }
        }
        uses
    }
}

fn repeated<'a>(names: impl Iterator<Item = &'a String>) -> Option<&'a String> {
    let mut seen = HashSet::new();
    names.into_iter().find(|x| !seen.insert(*x))
}
