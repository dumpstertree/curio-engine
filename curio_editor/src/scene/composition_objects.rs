use crate::prefab_transforms::local_matrix;
use crate::prefab_types::{is_transform, split_field, PrefabGameObjectRaw};
use curio_editor_api::{AssetPreview, SceneObject};
use glam::Mat4;

/// Every facet the game would draw in `root`, whose bases are filled in and whose assets are paths.
pub fn composition_objects(root: &PrefabGameObjectRaw) -> Vec<SceneObject> {
    let mut objects = vec![];
    walk(root, Mat4::IDENTITY, &mut vec![], &mut objects);
    objects
}

fn walk(node: &PrefabGameObjectRaw, parent: Mat4, path: &mut Vec<usize>, objects: &mut Vec<SceneObject>) {
    if !node.enabled {
        return;
    }
    let matrix = parent * local_matrix(node);
    // the game gives the root a transform, and does not draw a child without one
    if path.is_empty() || node.components.iter().any(|x| is_transform(&x.kind)) {
        for facet in node.components.iter().filter(|x| !is_transform(&x.kind)) {
            objects.push(SceneObject {
                path: path.clone(),
                name: node.name.clone(),
                facet: facet.kind.clone(),
                fields: facet
                    .fields
                    .iter()
                    .map(|field| split_field(field))
                    .collect(),
                matrix: matrix.to_cols_array_2d(),
            });
        }
    }
    for (i, child) in node.children.iter().enumerate() {
        path.push(i);
        walk(child, matrix, path, objects);
        path.pop();
    }
}

/// One object that shows the file at `uri`, its path in the project.
pub fn asset_object(preview: &AssetPreview, uri: &str) -> SceneObject {
    let mut fields = preview.others.clone();
    fields.push((preview.field.clone(), uri.to_string()));
    SceneObject {
        path: vec![],
        name: uri.rsplit('/').next().unwrap_or(uri).to_string(),
        facet: preview.facet.clone(),
        fields,
        matrix: Mat4::IDENTITY.to_cols_array_2d(),
    }
}
