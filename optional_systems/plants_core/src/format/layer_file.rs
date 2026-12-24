use crate::{Field, LayerType, Setting, Value, field};
use std::collections::BTreeMap;

/// One layer of a plant as the file has it: only the fields it sets, the rest take their defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerFile {
    /// Fixed name of the layer. Seeds are drawn from it, so editing one layer does not reshuffle the others.
    pub id: String,
    pub kind: LayerType,
    pub name: String,
    /// Off leaves the layer and its children out.
    pub on: bool,
    pub settings: BTreeMap<String, Setting>,
    pub layers: Vec<LayerFile>,
}

impl LayerFile {
    pub fn new(id: &str, kind: LayerType) -> LayerFile {
        LayerFile {
            id: id.to_string(),
            kind,
            name: String::new(),
            on: true,
            settings: BTreeMap::new(),
            layers: vec![],
        }
    }

    /// The name the editor shows: its own, or its id.
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() { &self.id } else { &self.name }
    }

    pub fn field(&self, name: &str) -> Option<&'static Field> {
        field(name, Some(self.kind))
    }

    /// The setting, or the field's default. A field this layer does not take is 0.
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

    pub fn toggle(&self, name: &str) -> bool {
        self.get(name).toggle()
    }

    pub fn text(&self, name: &str) -> String {
        self.get(name).text().to_string()
    }

    /// Every layer under this one, this one first, with its depth below it.
    pub fn walk(&self) -> Vec<(&LayerFile, usize)> {
        let mut out = vec![(self, 0)];
        for child in &self.layers {
            out.extend(child.walk().into_iter().map(|(x, depth)| (x, depth + 1)));
        }
        out
    }
}
