use crate::{Fix, LayerFile, Level, PlantState, Setting, Value, field, read, write};
use std::collections::BTreeMap;

/// A `.plant` file: the plant's own fields, its tree of layers, its detail levels and named states.
#[derive(Debug, Clone, PartialEq)]
pub struct PlantFile {
    /// By name, a group's as in `crown.height`. Only those the file sets.
    pub settings: BTreeMap<String, Setting>,
    pub layers: Vec<LayerFile>,
    pub levels: Vec<Level>,
    pub states: Vec<PlantState>,
}

impl Default for PlantFile {
    fn default() -> PlantFile {
        PlantFile {
            settings: BTreeMap::new(),
            layers: vec![],
            levels: Level::defaults(),
            states: vec![],
        }
    }
}

impl PlantFile {
    /// Reads a file, putting right whatever is broken or out of range. Never fails: the worst file is an empty plant.
    pub fn read(text: &str) -> (PlantFile, Vec<Fix>) {
        read::read(text)
    }

    pub fn write(&self) -> String {
        write::write(self)
    }

    pub fn get(&self, name: &str) -> Setting {
        match (self.settings.get(name), field(name, None)) {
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

    pub fn state(&self, name: &str) -> Option<&PlantState> {
        self.states.iter().find(|x| x.name == name)
    }

    /// Every layer, parents before children, with its depth.
    pub fn all_layers(&self) -> Vec<(&LayerFile, usize)> {
        self.layers.iter().flat_map(|x| x.walk()).collect()
    }

    pub fn layer(&self, id: &str) -> Option<&LayerFile> {
        self.all_layers()
            .into_iter()
            .map(|(x, _)| x)
            .find(|x| x.id == id)
    }

    /// The layer at `path`: which child to take at each depth.
    pub fn layer_at(&self, path: &[usize]) -> Option<&LayerFile> {
        let (first, rest) = path.split_first()?;
        let mut layer = self.layers.get(*first)?;
        for i in rest {
            layer = layer.layers.get(*i)?;
        }
        Some(layer)
    }

    pub fn layer_at_mut(&mut self, path: &[usize]) -> Option<&mut LayerFile> {
        let (first, rest) = path.split_first()?;
        let mut layer = self.layers.get_mut(*first)?;
        for i in rest {
            layer = layer.layers.get_mut(*i)?;
        }
        Some(layer)
    }

    /// An id no layer has yet, made from `name`.
    pub fn new_id(&self, name: &str) -> String {
        let base: String = name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let base = if base.is_empty() { "layer".to_string() } else { base };
        let taken: Vec<&str> = self
            .all_layers()
            .iter()
            .map(|(x, _)| x.id.as_str())
            .collect();
        (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") })
            .find(|x| !taken.contains(&x.as_str()))
            .unwrap()
    }
}
