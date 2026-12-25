use crate::{FieldDefault, FieldKind, Owner};

/// One field of the `.pile` format: what the file, the builder, the inspector and the docs all go by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    /// As in the file; one in a group is written `heap.height`.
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

    /// The name inside its group: `height` for `heap.height`.
    pub fn short_name(&self) -> &'static str {
        self.name.rsplit('.').next().unwrap_or(self.name)
    }
}
