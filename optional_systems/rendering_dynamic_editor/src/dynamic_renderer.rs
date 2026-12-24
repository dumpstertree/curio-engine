use curio_core::Matrix4x4;
use curio_editor_api::{AssetPreview, Description, Drawing, FacetRenderer, SceneObject};
use editor_meshes::MeshCache;
use gameplay::traits::field_override::FieldOverride;
use rendering_dynamic::facet::renderer_dynamic::RendererDynamic;

/// Draws `RendererDynamic` with the facet's own code, so a character moves as it does in the game.
#[derive(Default)]
pub struct DynamicRenderer {
    meshes: MeshCache,
}

impl FacetRenderer for DynamicRenderer {
    fn facets(&self) -> &[&str] {
        &["RendererDynamic"]
    }

    fn previews(&self) -> Vec<AssetPreview> {
        let preview = AssetPreview::new("anim", "RendererDynamic", "asset")
            .with("enabled", "true")
            .with("tint", "(1,1,1,1)")
            .with("looping", "true");
        // the skins have no back
        vec![preview.from_the_front()]
    }

    fn describe(&mut self, object: &SceneObject) -> Description {
        let Some(asset) = renderer(object).asset else { return Description::default() };
        let animations = asset.animation_names();
        Description::new("Skeleton")
            .fact("bones", asset.bone_count())
            .fact("slots", asset.slot_count())
            .fact("animations", animations.len())
            .choice("animation", animations)
    }

    fn draw(&mut self, objects: &[SceneObject], time: f64, out: &mut Drawing) {
        for (index, object) in objects.iter().enumerate() {
            let mut renderer = renderer(object);
            if !renderer.enabled {
                continue;
            }
            renderer.update_mesh(time);
            for call in renderer.draw_calls(&Matrix4x4 { model: object.matrix }) {
                self.meshes.add(index, &call, out);
            }
            out.moving |= object.field("looping") == Some("true");
        }
        self.meshes.finish();
    }
}

fn renderer(object: &SceneObject) -> RendererDynamic {
    // the trait's default is what a composition starts from in the game; the type's own `default` is another one
    let mut renderer = <RendererDynamic as Default>::default();
    for (field, value) in &object.fields {
        renderer.apply(field, value);
    }
    renderer
}
