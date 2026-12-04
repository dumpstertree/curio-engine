//! Turns the composition being edited into the scene the preview engine spawns (`preview/preview_stage.rs`).

use crate::fs_ops;
use crate::prefab_resolver;
use crate::prefab_types::{join_field, split_field, PrefabGameObjectRaw};
use crate::preview::PreviewScene;
use std::collections::HashMap;

/// `full` is the fully resolved tree (every inherited field in place), so its `base:` lines are dropped. The editor
/// stores asset fields as manifest ids while the renderer facets look assets up by name, so ids become manifest uris.
pub fn composition_scene(project_root: &str, full: &PrefabGameObjectRaw) -> PreviewScene {
    let id_to_uri: HashMap<String, String> = fs_ops::read_manifest(project_root)
        .into_iter()
        .map(|e| (e.id.to_string(), e.uri))
        .collect();
    let mut tree = full.clone();
    prepare(&mut tree, &id_to_uri);
    match prefab_resolver::dump_raw(&tree) {
        Ok(yaml) => PreviewScene::Composition { yaml },
        Err(_) => PreviewScene::Empty,
    }
}

fn prepare(node: &mut PrefabGameObjectRaw, id_to_uri: &HashMap<String, String>) {
    node.base = None;
    for component in &mut node.components {
        for field in &mut component.fields {
            let (key, value) = split_field(field);
            if key == "asset" {
                if let Some(uri) = id_to_uri.get(value.trim()) {
                    *field = join_field(&key, uri);
                }
            }
        }
    }
    for child in &mut node.children {
        prepare(child, id_to_uri);
    }
}
