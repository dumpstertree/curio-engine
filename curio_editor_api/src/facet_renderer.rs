use crate::{AssetPreview, DrawnMesh, SceneObject};

/// Draws one or more types of facet in the composition editor. The editor lights and shows what it returns.
pub trait FacetRenderer {
    /// The facets it draws, as in `RendererStatic`.
    fn facets(&self) -> &[&str];

    /// Types of file it can show by themselves. Optional.
    fn previews(&self) -> Vec<AssetPreview> {
        vec![]
    }

    /// Adds the meshes of all `objects` with one of its facets to `out`. Called for every frame of the scene.
    fn draw(&mut self, objects: &[SceneObject], out: &mut Vec<DrawnMesh>);
}
