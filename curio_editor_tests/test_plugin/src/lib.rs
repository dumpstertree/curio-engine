//! A small editor plugin, which `plugin_tests.rs` builds and loads as the editor does.
use curio_editor_api::{egui::Ui, Asset, AssetEditor, AssetPreview, DrawnMesh, EditorPlugin, FacetRenderer, MeshData, SceneObject, Vertex};
use std::sync::Arc;

struct ShoutEditor {
    shown: usize,
}

impl AssetEditor for ShoutEditor {
    fn extensions(&self) -> &[&str] {
        &["shout", ".LOUD"]
    }

    fn show(&mut self, ui: &mut Ui, asset: &mut Asset) {
        self.shown += 1;
        if asset.text == "panic" {
            panic!("on frame {}", self.shown);
        }
        ui.text_edit_singleline(asset.text);
        let id = ui.id().with("frames");
        ui.data_mut(|d| *d.get_temp_mut_or_default::<Vec<String>>(id) = vec![asset.text.clone()]);
        *asset.text = asset.text.to_uppercase();
    }
}

/// Draws a `Card` as a square of its `size`.
struct CardRenderer;

impl FacetRenderer for CardRenderer {
    fn facets(&self) -> &[&str] {
        &["Card"]
    }

    fn previews(&self) -> Vec<AssetPreview> {
        vec![AssetPreview::new(".CARD", "Card", "file").with("size", "2")]
    }

    fn draw(&mut self, objects: &[SceneObject], out: &mut Vec<DrawnMesh>) {
        for (index, object) in objects.iter().enumerate() {
            let size: f32 = object.field("size").unwrap().parse().unwrap();
            let corner = |x: f32, y: f32| Vertex {
                position: [x * size, y * size, 0.0],
                ..Default::default()
            };
            let mesh = MeshData {
                vertices: vec![corner(-0.5, -0.5), corner(0.5, -0.5), corner(0.5, 0.5), corner(-0.5, 0.5)],
                indices: vec![0, 1, 2, 0, 2, 3],
            };
            out.push(DrawnMesh {
                object: index,
                mesh: Arc::new(mesh),
                matrix: object.matrix,
                tint: [1.0; 4],
                texture: None,
                lit: true,
            });
        }
    }
}

curio_editor_api::editor_plugin!(EditorPlugin::new("Shout")
    .asset_editor(ShoutEditor { shown: 0 })
    .facet_renderer(CardRenderer));
