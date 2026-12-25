use crate::{FieldDefault, FieldKind, Owner};

/// One field of the `.cover` format: what the file, the builder, the inspector and the docs all go by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub name: &'static str,
    /// The inspector's fold it is shown in.
    pub group: &'static str,
    pub kind: FieldKind,
    pub default: FieldDefault,
    pub min: f32,
    pub max: f32,
    /// As in `m`, `°`, or empty.
    pub unit: &'static str,
    pub help: &'static str,
    /// `Owner::bit`s of those that take it.
    pub applies: u16,
}

impl Field {
    pub fn takes(&self, owner: Owner) -> bool {
        self.applies & owner.bit() != 0
    }
}
