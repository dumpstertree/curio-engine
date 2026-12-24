use crate::{FieldDefault, FieldKind, LayerType};

/// One field of the `.plant` format: what the file, the grower, the inspector and the docs all go by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    /// As in the file; a plant's own fields in a group are written `crown.height`.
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
    /// `LayerType::bit`s of the layers that take it; 0 for the plant's own fields.
    pub applies: u16,
}

impl Field {
    pub fn takes(&self, layer: Option<LayerType>) -> bool {
        match layer {
            Some(layer) => self.applies & layer.bit() != 0,
            None => self.applies == 0,
        }
    }

    pub fn is_angle(&self) -> bool {
        self.unit.starts_with('°')
    }

    /// The name inside its group: `height` for `crown.height`.
    pub fn short_name(&self) -> &'static str {
        self.name.rsplit('.').next().unwrap_or(self.name)
    }
}
