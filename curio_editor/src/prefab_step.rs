use crate::prefab_types::PrefabGameObjectRaw;

/// A composition as it was at one moment, and which object was selected in it.
#[derive(Debug, Clone, PartialEq)]
pub struct PrefabStep {
    pub raw: PrefabGameObjectRaw,
    pub selected: Option<Vec<usize>>,
}
