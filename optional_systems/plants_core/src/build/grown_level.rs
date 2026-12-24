use crate::{GrownMesh, LevelStats};

/// One detail level of a grown plant.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GrownLevel {
    /// Metres from the camera it takes over at.
    pub from: f32,
    pub casts_shadows: bool,
    /// Stems: solid.
    pub bark: GrownMesh,
    /// Leaves, clusters, fronds and blooms: cut out.
    pub leaves: GrownMesh,
    /// A flat picture of the plant, past `flat_from`.
    pub flat: bool,
    pub stats: LevelStats,
}
