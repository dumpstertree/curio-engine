use crate::{FieldDefault, FieldKind, Owner, Setting};

/// One field of the `.placement` format: what the file, the rules, the inspector and the docs all go by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub name: &'static str,
    /// The inspector's fold it is shown in.
    pub group: &'static str,
    pub kind: FieldKind,
    pub default: FieldDefault,
    pub min: f32,
    pub max: f32,
    /// As in `units`, `°`, or empty.
    pub unit: &'static str,
    pub help: &'static str,
    /// `Owner::bit`s of the pieces that take it.
    pub applies: u16,
}

impl Field {
    pub fn takes(&self, owner: Owner) -> bool {
        self.applies & owner.bit() != 0
    }

    pub fn setting(&self) -> Setting {
        FieldDefault::setting(self)
    }
}
