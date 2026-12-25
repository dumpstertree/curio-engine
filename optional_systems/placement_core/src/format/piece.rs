use crate::{Owner, Setting, field};
use std::collections::BTreeMap;

/// One map, rule, area, gathered piece or preview look of a file: its id and the fields that were set.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub owner: Owner,
    /// What others use it by. A rule's random choices come from it.
    pub id: String,
    /// What a rule is shown as; its id when empty.
    pub name: String,
    pub on: bool,
    pub settings: BTreeMap<String, Setting>,
}

impl Piece {
    pub fn new(owner: Owner, id: &str) -> Piece {
        Piece {
            owner,
            id: id.to_string(),
            name: String::new(),
            on: true,
            settings: BTreeMap::new(),
        }
    }

    pub fn title(&self) -> &str {
        if self.name.is_empty() { &self.id } else { &self.name }
    }

    /// The field as set here, or its default. What a rule inherits is in `PlacementFile::resolved`.
    pub fn get(&self, name: &str) -> Setting {
        match self.settings.get(name) {
            Some(x) => x.clone(),
            None => field(name, self.owner).map_or(Setting::Number(0.0), |x| x.setting()),
        }
    }

    pub fn set(&mut self, name: &str, setting: Setting) {
        self.settings.insert(name.to_string(), setting);
    }
}
