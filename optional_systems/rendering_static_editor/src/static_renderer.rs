use crate::mesh_cache::MeshCache;
use curio_core::Matrix4x4;
use curio_editor_api::{AssetPreview, DrawnMesh, FacetRenderer, SceneObject};
use gameplay::traits::field_override::FieldOverride;
use rendering_static::RendererStatic;

/// Draws `RendererStatic` with the facet's own code, so a model looks as the game would build it.
#[derive(Default)]
pub struct StaticRenderer {
    meshes: MeshCache,
}

impl FacetRenderer for StaticRenderer {
    fn facets(&self) -> &[&str] {
        &["RendererStatic"]
    }

    fn previews(&self) -> Vec<AssetPreview> {
        vec![AssetPreview::new("glb", "RendererStatic", "asset").with("tint", "(1,1,1,1)")]
    }

    fn draw(&mut self, objects: &[SceneObject], out: &mut Vec<DrawnMesh>) {
        for (index, object) in objects.iter().enumerate() {
            // the trait's default is what a composition starts from in the game; the type's own `default` is another one
            let mut renderer = <RendererStatic as Default>::default();
            for (field, value) in &object.fields {
                renderer.apply(field, value);
            }
            for call in renderer.draw_calls(&Matrix4x4 { model: object.matrix }) {
                self.meshes.add(index, &call, out);
            }
        }
        self.meshes.forget_unused();
    }
}
