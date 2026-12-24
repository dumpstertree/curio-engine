use crate::{AssetPreview, Description, Drawing, SceneObject};

/// Draws one or more types of facet in the composition editor. The editor lights and shows what it returns.
pub trait FacetRenderer {
    /// The facets it draws, as in `RendererStatic`.
    fn facets(&self) -> &[&str];

    /// Types of file it can show by themselves. Optional.
    fn previews(&self) -> Vec<AssetPreview> {
        vec![]
    }

    /// What the editor shows beside a file, and lets the user pick for its preview. Called every frame. Optional.
    fn describe(&mut self, _object: &SceneObject) -> Description {
        Description::default()
    }

    /// Adds the meshes of all `objects` with one of its facets to `out`. Called for every frame of the scene, `time` being
    /// the seconds since the editor started.
    fn draw(&mut self, objects: &[SceneObject], time: f64, out: &mut Drawing);
}
