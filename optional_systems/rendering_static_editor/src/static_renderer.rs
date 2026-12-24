use curio_core::Matrix4x4;
use curio_editor_api::{AssetPreview, Description, Drawing, FacetRenderer, SceneObject};
use editor_meshes::MeshCache;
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

    fn describe(&mut self, object: &SceneObject) -> Description {
        let Some(asset) = renderer(object).asset else { return Description::default() };
        let triangles: usize = asset.mesh.iter().map(|x| x.indicies.len() / 3).sum();
        Description::new("Mesh")
            .fact("meshes", asset.mesh.len())
            .fact("triangles", triangles)
    }

    fn draw(&mut self, objects: &[SceneObject], _time: f64, out: &mut Drawing) {
        for (index, object) in objects.iter().enumerate() {
            for call in renderer(object).draw_calls(&Matrix4x4 { model: object.matrix }) {
                self.meshes.add(index, &call, out);
            }
        }
        self.meshes.finish();
    }
}

fn renderer(object: &SceneObject) -> RendererStatic {
    // the trait's default is what a composition starts from in the game; the type's own `default` is another one
    let mut renderer = <RendererStatic as Default>::default();
    for (field, value) in &object.fields {
        renderer.apply(field, value);
    }
    renderer
}
