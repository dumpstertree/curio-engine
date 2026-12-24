use crate::DrawnMesh;

/// What a `FacetRenderer` makes of the objects it is given.
#[derive(Clone, Default)]
pub struct Drawing {
    pub meshes: Vec<DrawnMesh>,
    /// It looks different a moment later, so the editor has to keep drawing.
    pub moving: bool,
}
