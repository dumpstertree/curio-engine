use crate::guarded::guard;
use crate::{AssetPreview, Description, Drawing, FacetRenderer, SceneObject};

/// A `FacetRenderer` whose panics come back as errors, for the reason `Guarded` gives.
pub trait GuardedRenderer {
    fn facets(&self) -> Result<Vec<String>, String>;
    fn previews(&self) -> Result<Vec<AssetPreview>, String>;
    fn describe(&mut self, object: &SceneObject) -> Result<Description, String>;
    fn draw(&mut self, objects: &[SceneObject], time: f64) -> Result<Drawing, String>;
}

impl<T: FacetRenderer> GuardedRenderer for T {
    fn facets(&self) -> Result<Vec<String>, String> {
        guard(|| {
            FacetRenderer::facets(self)
                .iter()
                .map(|x| x.to_string())
                .collect()
        })
    }

    fn previews(&self) -> Result<Vec<AssetPreview>, String> {
        guard(|| FacetRenderer::previews(self))
    }

    fn describe(&mut self, object: &SceneObject) -> Result<Description, String> {
        guard(|| FacetRenderer::describe(self, object))
    }

    fn draw(&mut self, objects: &[SceneObject], time: f64) -> Result<Drawing, String> {
        guard(|| {
            let mut out = Drawing::default();
            FacetRenderer::draw(self, objects, time, &mut out);
            out
        })
    }
}
