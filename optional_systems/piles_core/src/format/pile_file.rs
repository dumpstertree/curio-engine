use crate::{Fix, Level, Owner, PieceFile, Setting, Value, field, read, write};
use std::collections::BTreeMap;

/// A `.pile` file: the pile's own fields, its pieces from the first put down to the last, and its detail levels.
#[derive(Debug, Clone, PartialEq)]
pub struct PileFile {
    /// By name, a group's as in `heap.height`. Only those the file sets.
    pub settings: BTreeMap<String, Setting>,
    pub pieces: Vec<PieceFile>,
    pub levels: Vec<Level>,
}

impl Default for PileFile {
    fn default() -> PileFile {
        PileFile {
            settings: BTreeMap::new(),
            pieces: vec![],
            levels: Level::defaults(),
        }
    }
}

impl PileFile {
    /// Reads a file, putting right whatever is broken or out of range. Never fails: the worst file is an empty pile.
    pub fn read(text: &str) -> (PileFile, Vec<Fix>) {
        read::read(text)
    }

    pub fn write(&self) -> String {
        write::write(self)
    }

    pub fn get(&self, name: &str) -> Setting {
        match (self.settings.get(name), field(name, Owner::Pile)) {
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

    pub fn piece(&self, id: &str) -> Option<&PieceFile> {
        self.pieces.iter().find(|x| x.id == id)
    }

    /// The colour field `name` of `part`, else of `piece`, else the pile's own.
    pub fn colour_setting(&self, piece: &PieceFile, part: Option<&PieceFile>, name: &str) -> Setting {
        part.and_then(|x| x.settings.get(name))
            .or(piece.settings.get(name))
            .cloned()
            .unwrap_or_else(|| self.get(name))
    }

    /// The names of the `.glb` files its pieces are made from.
    pub fn model_names(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for piece in &self.pieces {
            if let Setting::Weights(list) = piece.get("models") {
                for (name, _) in list {
                    if !name.is_empty() && !out.contains(&name) {
                        out.push(name);
                    }
                }
            }
        }
        out
    }

    /// An id none of `taken` has yet, made from `name`.
    pub fn new_id(taken: &[PieceFile], name: &str) -> String {
        let base: String = name
            .trim()
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        let base = if base.is_empty() { "piece".to_string() } else { base };
        (1..)
            .map(|n| if n == 1 { base.clone() } else { format!("{base}_{n}") })
            .find(|x| taken.iter().all(|p| p.id != *x))
            .unwrap()
    }
}
