use crate::EditTarget;

/// One field of a running game's object to change, with the value as a composition would write it: `true`, `1.5`, `(0, 1, 0)`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FieldEdit {
    pub target: EditTarget,
    pub component: String,
    pub field: String,
    pub value: String,
}
