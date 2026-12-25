use crate::{Fix, Owner, PartFile, Setting, field, read, write};
use placement_core::PlacementFile;
use std::collections::BTreeMap;

/// A `.cover` file: the cover's own fields, the patterns its layers share, maps of the ground in placement's own format,
/// and the layers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoverFile {
    /// Only those the file sets.
    pub settings: BTreeMap<String, Setting>,
    /// `fields` in the file, in its order.
    pub patterns: Vec<PartFile>,
    /// Holds `maps` and nothing else.
    pub ground: PlacementFile,
    pub layers: Vec<PartFile>,
}

impl CoverFile {
    /// Reads a file, putting right whatever is broken or out of range. Never fails: the worst file is an empty cover.
    pub fn read(text: &str) -> (CoverFile, Vec<Fix>) {
        read::read(text)
    }

    pub fn write(&self) -> String {
        write::write(self)
    }

    pub fn get(&self, name: &str) -> Setting {
        match (self.settings.get(name), field(name, Owner::Cover)) {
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

    pub fn layer(&self, id: &str) -> Option<&PartFile> {
        self.layers.iter().find(|x| x.id == id)
    }

    pub fn pattern(&self, id: &str) -> Option<&PartFile> {
        self.patterns.iter().find(|x| x.id == id)
    }

    /// Renames a pattern and every use of it. False when the name is empty or taken.
    pub fn rename_pattern(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        if new.is_empty() || new == old || self.pattern(new).is_some() {
            return false;
        }
        for pattern in self.patterns.iter_mut().filter(|x| x.id == old) {
            pattern.id = new.to_string();
        }
        for (name, setting) in self.layers.iter_mut().flat_map(|x| &mut x.settings) {
            match setting {
                Setting::Value(v) if v.by == old => v.by = new.to_string(),
                Setting::Text(x) if name == "colour_by" && x == old => *x = new.to_string(),
                Setting::Spans(list) => list
                    .iter_mut()
                    .filter(|x| x.0 == old)
                    .for_each(|x| x.0 = new.to_string()),
                _ => {}
            }
        }
        true
    }

    /// The names of everything its layers and patterns read that is not a pattern: maps of the ground.
    pub fn map_names(&self) -> Vec<String> {
        let mut out: Vec<String> = self.patterns.iter().map(|x| x.text("paint")).collect();
        for layer in self.layers.iter().filter(|x| x.on) {
            for name in ["needs", "likes"] {
                if let Setting::Spans(list) = layer.get(name) {
                    out.extend(list.into_iter().map(|x| x.0));
                }
            }
        }
        out.retain(|x| !x.is_empty() && self.pattern(x).is_none());
        out.sort();
        out.dedup();
        out
    }

    /// The names of the `.glb` files its layers are made from.
    pub fn model_names(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for layer in &self.layers {
            if let Setting::Weights(list) = layer.get("models") {
                for (name, _) in list {
                    if !name.is_empty() && !out.contains(&name) {
                        out.push(name);
                    }
                }
            }
        }
        out
    }

    /// The names of the pictures of the artist's its cards are cut from.
    pub fn picture_names(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for name in self.layers.iter().map(|x| x.text("picture")) {
            if !name.is_empty() && !crate::MADE_PICTURES.contains(&name.as_str()) && !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }

    /// The `n`th of the seeds the designer approved, or `n` itself when there are none.
    pub fn approved_seed(&self, n: u64) -> u64 {
        match self.get("seeds") {
            Setting::Numbers(list) if !list.is_empty() => list[(n % list.len() as u64) as usize] as u64,
            _ => n,
        }
    }

    /// An id none of `taken` has yet, made from `name`.
    pub fn new_id(taken: &[PartFile], name: &str) -> String {
        let base: String = name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let base = if base.is_empty() { "layer".to_string() } else { base };
        (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") })
            .find(|x| taken.iter().all(|p| p.id != *x))
            .unwrap()
    }
}
