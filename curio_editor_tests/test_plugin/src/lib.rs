//! A small editor plugin, which `plugin_tests.rs` builds and loads as the editor does.
use curio_editor_api::{egui::Ui, Asset, AssetEditor, AssetPreview, Description, Drawing, DrawnMesh, EditorPlugin, FacetRenderer, MeshData, SceneObject, Vertex};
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

    fn describe(&mut self, object: &SceneObject) -> Description {
        let size = object.field("size").unwrap_or("1");
        Description::new("Card")
            .fact("size", size.parse::<f32>().unwrap())
            .choice("suit", vec!["hearts".into(), "spades".into()])
    }

    fn draw(&mut self, objects: &[SceneObject], time: f64, out: &mut Drawing) {
        for (index, object) in objects.iter().enumerate() {
            out.moving |= object.field("spin") == Some("true");
            let size: f32 = object.field("size").unwrap().parse().unwrap();
            let corner = |x: f32, y: f32| Vertex {
                position: [x * size, y * size, 0.0],
                ..Default::default()
            };
            let mesh = MeshData {
                vertices: vec![corner(-0.5, -0.5), corner(0.5, -0.5), corner(0.5, 0.5), corner(-0.5, 0.5)],
                indices: vec![0, 1, 2, 0, 2, 3],
            };
            out.meshes.push(DrawnMesh {
                object: index,
                mesh: Arc::new(mesh),
                matrix: object.matrix,
                // so a test can see the time
                tint: [time as f32; 4],
                texture: None,
                lit: true,
                vegetation: None,
            });
        }
    }
}

curio_editor_api::editor_plugin!(EditorPlugin::new("Shout")
    .asset_editor(ShoutEditor { shown: 0 })
    .facet_renderer(CardRenderer));
