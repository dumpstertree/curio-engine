use crate::input_schemes::{InputCode, InputPlayer, InputScheme, InputSchemes};
use eframe::egui;
use std::{collections::HashSet, time::SystemTime};

/// The Input tab: the project's `input.manifest` and what is picked in it. Every edit is saved at once.
pub struct InputState {
    pub schemes: InputSchemes,
    /// Why the file could not be read. Nothing can be edited until that is fixed, so a broken file is never overwritten.
    pub read_error: Option<String>,
    pub save_error: Option<String>,
    pub scheme: usize,
    /// None while the scheme itself is picked rather than one of its players.
    pub player: Option<usize>,
    pub action: Option<String>,
    /// The picked action takes the next key pressed.
    pub capturing: bool,
    /// Schemes whose players are hidden in the tree.
    pub closed: HashSet<String>,
    /// Shown under the name field after a rename was refused.
    pub name_note: Option<&'static str>,
    /// The name field takes the keyboard on the next frame.
    pub focus_name: bool,
    /// The remove button was clicked once and waits for the second click.
    pub confirm_remove: bool,
    /// Modifiers have no key events, so a press shows as a change from these.
    pub modifiers: egui::Modifiers,
    path: String,
    // the file's modified time when last read or written; the outer None means never read
    stamp: Option<Option<SystemTime>>,
}

impl InputState {
    pub fn new(project_path: &str) -> InputState {
        InputState {
            schemes: InputSchemes::default(),
            read_error: None,
            save_error: None,
            scheme: 0,
            player: None,
            action: None,
            capturing: false,
            closed: HashSet::new(),
            name_note: None,
            focus_name: false,
            confirm_remove: false,
            modifiers: egui::Modifiers::NONE,
            path: format!("{}/{}", project_path.trim_end_matches('/'), InputSchemes::FILE_NAME),
            stamp: None,
        }
    }

    /// Reads the file again if it changed since the last read or save, so edits made in a text editor are kept.
    pub fn sync(&mut self) {
        let modified = self.modified();
        if self.stamp == Some(modified) {
            return;
        }
        self.stamp = Some(modified);
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(e.to_string()),
        };
        match text.and_then(|text| InputSchemes::parse(&text)) {
            Ok(schemes) => {
                self.schemes = schemes;
                self.read_error = None;
            }
            Err(e) => self.read_error = Some(e),
        }
        let player = self.player.filter(|p| *p < self.schemes.players.len());
        let action = self.action.take();
        self.pick(
            self.scheme
                .min(self.schemes.schemes.len().saturating_sub(1)),
            player,
        );
        self.action = action.filter(|a| self.current().is_some_and(|s| s.has(a)));
    }

    pub fn save(&mut self) {
        if self.read_error.is_some() {
            return;
        }
        self.save_error = self
            .schemes
            .to_text()
            .and_then(|text| std::fs::write(&self.path, text).map_err(|e| e.to_string()))
            .err();
        self.stamp = Some(self.modified());
    }

    fn modified(&self) -> Option<SystemTime> {
        std::fs::metadata(&self.path)
            .and_then(|m| m.modified())
            .ok()
    }

    pub fn current(&self) -> Option<&InputScheme> {
        self.schemes.schemes.get(self.scheme)
    }

    pub fn pick(&mut self, scheme: usize, player: Option<usize>) {
        self.scheme = scheme;
        self.player = player;
        self.pick_action(None);
    }

    pub fn pick_action(&mut self, action: Option<String>) {
        self.action = action;
        self.capturing = false;
        self.name_note = None;
        self.confirm_remove = false;
    }

    pub fn add_scheme(&mut self) {
        let name = free_name("scheme_", |name| self.schemes.schemes.iter().any(|x| x.name == name));
        self.schemes.schemes.push(InputScheme::new(&name));
        self.pick(self.schemes.schemes.len() - 1, None);
        self.focus_name = true;
        self.save();
    }

    pub fn add_player(&mut self) {
        let name = free_name("Player ", |name| self.schemes.players.iter().any(|x| x.name == name));
        self.schemes.players.push(InputPlayer::new(&name));
        self.pick(self.scheme, Some(self.schemes.players.len() - 1));
        self.save();
    }

    pub fn add_action(&mut self, axis: bool) {
        let Some(scheme) = self.schemes.schemes.get_mut(self.scheme) else { return };
        let name = free_name("action_", |name| scheme.has(name));
        if axis {
            scheme.axes.push(name.clone());
        } else {
            scheme.buttons.push(name.clone());
        }
        self.pick_action(Some(name));
        self.focus_name = true;
        self.save();
    }

    /// Gives the picked player's picked action `code`, or clears it.
    pub fn assign(&mut self, code: Option<InputCode>) {
        self.capturing = false;
        let (Some(scheme), Some(player), Some(action)) = (self.current().map(|s| s.name.clone()), self.player, self.action.clone()) else {
            return;
        };
        self.schemes.players[player].set_key(&scheme, &action, code);
        self.save();
    }

    /// The player's key for an action of `scheme`, unless it is the wrong kind for that action.
    pub fn key(&self, scheme: &InputScheme, player: usize, action: &str) -> Option<InputCode> {
        let code = self
            .schemes
            .players
            .get(player)?
            .key(&scheme.name, action)?;
        let axis = scheme.axes.iter().any(|x| x == action);
        (matches!(code, InputCode::Axis(_)) == axis).then_some(code)
    }

    /// How many of the scheme's actions the player has a key for.
    pub fn assigned(&self, scheme: &InputScheme, player: usize) -> usize {
        scheme
            .actions()
            .filter(|action| self.key(scheme, player, action).is_some())
            .count()
    }

    /// Everyone else in the scheme using this action's key, as "Player 2 jump". Sharing the cursor is normal, so axes never clash.
    pub fn clashes(&self, scheme: &InputScheme, player: usize, action: &str) -> Vec<String> {
        let Some(code @ InputCode::Button(_)) = self.key(scheme, player, action) else { return vec![] };
        self.schemes
            .uses(&scheme.name, code)
            .into_iter()
            .filter(|(p, a)| (*p, *a) != (player, action))
            .map(|(p, a)| if p == player { a.to_string() } else { format!("{} {}", self.schemes.players[p].name, a) })
            .collect()
    }
}

fn free_name(prefix: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..)
        .map(|i| format!("{prefix}{i}"))
        .find(|name| !taken(name))
        .unwrap_or_default()
}
