use crate::{ElementType, Field, Owner, Setting, Value, field};
use std::collections::BTreeMap;

/// One layer or one pattern as the file has it: only the fields it sets, the rest take their defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct PartFile {
    pub owner: Owner,
    /// Its fixed name. A layer's seeds are drawn from it, so editing one does not reshuffle the others. A pattern is
    /// followed by it.
    pub id: String,
    /// The name shown for a layer, so it can be renamed without reshuffling it.
    pub name: String,
    pub on: bool,
    pub settings: BTreeMap<String, Setting>,
}

impl PartFile {
    fn new(owner: Owner, id: &str) -> PartFile {
        PartFile {
            owner,
            id: id.to_string(),
            name: String::new(),
            on: true,
            settings: BTreeMap::new(),
        }
    }

    pub fn layer(id: &str, element: ElementType) -> PartFile {
        PartFile::new(Owner::Layer(element), id)
    }

    pub fn pattern(id: &str) -> PartFile {
        PartFile::new(Owner::Pattern, id)
    }

    /// What a layer is made of.
    pub fn element(&self) -> Option<ElementType> {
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

    pub fn value(&self, name: &str) -> Value {
        self.get(name).value()
    }

    pub fn text(&self, name: &str) -> String {
        self.get(name).text().to_string()
    }

    /// Makes a layer of something else, dropping the settings that has no field for.
    pub fn set_element(&mut self, element: ElementType) {
        self.owner = Owner::Layer(element);
        let owner = self.owner;
        // a size or a tilt means something else on another element
        self.settings
            .retain(|name, _| field(name, owner).is_some_and(|x| x.group != "Shape"));
    }

    /// The patterns it follows, each with the field that does.
    pub fn follows(&self) -> Vec<(&str, &str)> {
        let mut out = vec![];
        for (name, setting) in &self.settings {
            match setting {
                Setting::Value(v) if !v.by.is_empty() => out.push((name.as_str(), v.by.as_str())),
                Setting::Text(x) if name == "colour_by" && !x.is_empty() => out.push((name.as_str(), x.as_str())),
                _ => {}
            }
        }
        out
    }
}
