//! Composes an object's transform with those of the objects it is in. `scene/composition_objects.rs` places what is drawn
//! with it, and `prefab_gizmo.rs` its move/rotate/scale handles.

use crate::prefab_types::{euler_deg_to_quat, is_transform, read_transform_fields, PrefabGameObjectRaw};
use glam::{Mat4, Quat, Vec3};

/// A node's own local transform matrix (identity if it has no
/// `Transform3D` component at all).
pub fn local_matrix(node: &PrefabGameObjectRaw) -> Mat4 {
    let Some(transform_comp) = node.components.iter().find(|c| is_transform(&c.kind)) else {
        return Mat4::IDENTITY;
    };
    let t = read_transform_fields(transform_comp);
    let q = euler_deg_to_quat(t.rotation);
    Mat4::from_scale_rotation_translation(Vec3::new(t.scale.x, t.scale.y, t.scale.z), Quat::from_xyzw(q.x, q.y, q.z, q.w), Vec3::new(t.position.x, t.position.y, t.position.z))
}

/// Returns `(world_matrix_of_target, world_matrix_of_targets_parent)` by
/// walking `root` down `path`. The parent's world matrix is what a gizmo
/// drag's world-space delta needs to be run through (as a vector, not a
/// point — no translation) to get the equivalent delta in the target's own
/// parent-local `position` field.
pub fn world_matrices_for_path(root: &PrefabGameObjectRaw, path: &[usize]) -> (Mat4, Mat4) {
    let mut current = root;
    let mut world = local_matrix(current);
    let mut parent_world = Mat4::IDENTITY;
    for &idx in path {
        parent_world = world;
        current = &current.children[idx];
        world = world * local_matrix(current);
    }
    (world, parent_world)
}
