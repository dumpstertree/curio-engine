//! A small editor plugin, which `plugin_tests.rs` builds and loads as the editor does.
use curio_editor_api::{egui::Ui, Asset, AssetEditor, EditorPlugin};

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

curio_editor_api::editor_plugin!(EditorPlugin::new("Shout").asset_editor(ShoutEditor { shown: 0 }));
