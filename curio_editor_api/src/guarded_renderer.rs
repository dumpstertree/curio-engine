use crate::guarded::guard;
use crate::{AssetPreview, DrawnMesh, FacetRenderer, SceneObject};

/// A `FacetRenderer` whose panics come back as errors, for the reason `Guarded` gives.
pub trait GuardedRenderer {
    fn facets(&self) -> Result<Vec<String>, String>;
    fn previews(&self) -> Result<Vec<AssetPreview>, String>;
    fn draw(&mut self, objects: &[SceneObject]) -> Result<Vec<DrawnMesh>, String>;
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

    fn draw(&mut self, objects: &[SceneObject]) -> Result<Vec<DrawnMesh>, String> {
        guard(|| {
            let mut out = vec![];
            FacetRenderer::draw(self, objects, &mut out);
            out
        })
    }
}
