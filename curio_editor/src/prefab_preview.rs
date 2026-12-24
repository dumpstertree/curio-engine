//! Turns the composition being edited into the scene the preview engine spawns (`preview/preview_stage.rs`).

use crate::fs_ops;
use crate::prefab_resolver;
use crate::prefab_types::{join_field, split_field, PrefabGameObjectRaw};
use crate::preview::PreviewScene;
use std::collections::HashMap;

/// `full` is the fully resolved tree (every inherited field in place), so its `base:` lines are dropped. The editor
/// stores asset fields as manifest ids while the renderer facets look assets up by name, so ids become manifest uris.
pub fn with_asset_paths(project_root: &str, full: &PrefabGameObjectRaw) -> PrefabGameObjectRaw {
    let id_to_uri: HashMap<String, String> = fs_ops::read_manifest(project_root)
        .into_iter()
        .map(|e| (e.id.to_string(), e.uri))
        .collect();
    let mut tree = full.clone();
    prepare(&mut tree, &id_to_uri);
    tree
}

/// The preview engine still draws whole compositions that have one of these, until plugins draw them all.
const DRAWN_BY_PREVIEW: &[&str] = &["RendererImage", "RendererText", "UiNode"];

/// Whether `node` has something only the preview engine draws. Ui needs no transform, so this looks at every facet.
pub fn needs_preview(node: &PrefabGameObjectRaw, plugin_facets: &[String]) -> bool {
    let is_old = |kind: &String| DRAWN_BY_PREVIEW.contains(&kind.as_str()) && !plugin_facets.contains(kind);
    node.enabled
        && (node.components.iter().any(|x| is_old(&x.kind))
            || node
                .children
                .iter()
                .any(|x| needs_preview(x, plugin_facets)))
}

/// `tree` as `with_asset_paths` gives it. What plugins draw is left out when none does, so switching one off hides its
/// facets here too, but not while they are still `loading`.
pub fn composition_scene(mut tree: PrefabGameObjectRaw, plugin_facets: &[String], loading: bool) -> PreviewScene {
    for facet in ["RendererStatic", "RendererDynamic"] {
        if !loading && !plugin_facets.iter().any(|x| x == facet) {
            remove_facet(&mut tree, facet);
        }
    }
    match prefab_resolver::dump_raw(&tree) {
        Ok(yaml) => PreviewScene::Composition { yaml },
        Err(_) => PreviewScene::Empty,
    }
}

fn remove_facet(node: &mut PrefabGameObjectRaw, kind: &str) {
    node.components.retain(|x| x.kind != kind);
    for child in &mut node.children {
        remove_facet(child, kind);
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
