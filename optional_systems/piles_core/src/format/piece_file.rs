use crate::{Field, Owner, Setting, ShapeType, Value, field};
use std::collections::BTreeMap;

/// One kind of piece as the file has it, or one part of a `parts` piece: only the fields it sets, the rest take their
/// defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct PieceFile {
    /// Its fixed name. Seeds are drawn from it, so editing one piece does not reshuffle the others.
    pub id: String,
    /// The name shown, so a piece can be renamed without reshuffling it.
    pub name: String,
    pub on: bool,
    pub shape: ShapeType,
    pub settings: BTreeMap<String, Setting>,
    pub is_part: bool,
    /// What a `parts` piece is made of.
    pub parts: Vec<PieceFile>,
}

impl PieceFile {
    pub fn new(id: &str, shape: ShapeType) -> PieceFile {
        PieceFile {
            id: id.to_string(),
            name: String::new(),
            on: true,
            shape,
            settings: BTreeMap::new(),
            is_part: false,
            parts: vec![],
        }
    }

    pub fn new_part(id: &str, shape: ShapeType) -> PieceFile {
        PieceFile { is_part: true, ..PieceFile::new(id, shape) }
    }

    pub fn owner(&self) -> Owner {
        if self.is_part { Owner::Part(self.shape) } else { Owner::Piece(self.shape) }
    }

    /// The name the editor shows: its own, or its id.
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() { &self.id } else { &self.name }
    }

    pub fn field(&self, name: &str) -> Option<&'static Field> {
        field(name, self.owner())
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

    pub fn toggle(&self, name: &str) -> bool {
        self.get(name).toggle()
    }

    pub fn text(&self, name: &str) -> String {
        self.get(name).text().to_string()
    }

    /// Three numbers, as of a place or a turn.
    pub fn vector(&self, name: &str) -> [f32; 3] {
        match self.get(name) {
            Setting::Numbers(x) if x.len() == 3 => [x[0], x[1], x[2]],
            _ => [0.0; 3],
        }
    }

    /// Makes it another shape, dropping the settings that shape has no field for.
    pub fn set_shape(&mut self, shape: ShapeType) {
        self.shape = shape;
        let owner = self.owner();
        self.settings.retain(|name, _| field(name, owner).is_some());
        if shape != ShapeType::Parts {
            self.parts.clear();
        }
    }
}
