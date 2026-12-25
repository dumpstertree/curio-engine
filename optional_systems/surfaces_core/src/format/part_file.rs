use crate::{Colour, Curve, Field, LayerType, Owner, Setting, field};
use std::collections::BTreeMap;

/// The base, the pattern or one layer as the file has it: only the fields it sets, the rest take their defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct PartFile {
    pub owner: Owner,
    /// A layer's fixed name. Its seeds are drawn from it, so editing one layer does not reshuffle the others.
    pub id: String,
    /// The name shown for a layer, so it can be renamed without reshuffling it.
    pub name: String,
    pub on: bool,
    pub settings: BTreeMap<String, Setting>,
}

impl PartFile {
    pub fn new(owner: Owner, id: &str) -> PartFile {
        PartFile {
            owner,
            id: id.to_string(),
            name: String::new(),
            on: true,
            settings: BTreeMap::new(),
        }
    }

    pub fn layer(id: &str, kind: LayerType) -> PartFile {
        PartFile::new(Owner::Layer(kind), id)
    }

    /// What a layer does.
    pub fn kind(&self) -> Option<LayerType> {
        match self.owner {
            Owner::Layer(x) => Some(x),
            _ => None,
        }
    }

    /// The name the editor shows: its own, or its id.
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() { &self.id } else { &self.name }
    }

    pub fn field(&self, name: &str) -> Option<&'static Field> {
        field(name, self.owner)
    }

    /// The setting, or the field's default. A field it does not take is 0.
    pub fn get(&self, name: &str) -> Setting {
        match (self.settings.get(name), self.field(name)) {
            (Some(x), _) => x.clone(),
            (None, Some(field)) => field.default.setting(),
            (None, None) => Setting::Number(0.0),
        }
    }

    pub fn number(&self, name: &str) -> f32 {
        self.get(name).number()
    }

    pub fn text(&self, name: &str) -> String {
        self.get(name).text().to_string()
    }

    pub fn two(&self, name: &str) -> [f32; 2] {
        match self.get(name) {
            Setting::Numbers(x) if x.len() == 2 => [x[0], x[1]],
            _ => [0.0; 2],
        }
    }

    pub fn colour(&self, name: &str) -> Colour {
        match self.get(name) {
            Setting::Colour(Some(x)) => x,
            _ => Colour::new(0.5, 0.5, 0.5),
        }
    }

    /// Never empty.
    pub fn colours(&self, name: &str) -> Vec<Colour> {
        match self.get(name) {
            Setting::Colours(x) if !x.is_empty() => x,
            _ => vec![Colour::new(0.5, 0.5, 0.5)],
        }
    }

    pub fn curve(&self, name: &str) -> Curve {
        match self.get(name) {
            Setting::Curve(x) => x,
            _ => Curve::flat(),
        }
    }

    /// Makes a layer do something else, keeping what means the same there.
    pub fn set_kind(&mut self, kind: LayerType) {
        self.owner = Owner::Layer(kind);
        let owner = self.owner;
        self.settings
            .retain(|name, _| name != "size" && field(name, owner).is_some());
    }
}
