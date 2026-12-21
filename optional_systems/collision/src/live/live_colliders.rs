use curio_core::Matrix4x4;
use gameplay::{built_in::facet::transform::transform3d::Transform3D, context_3d::Context3D, form::Form, traits::facet_common::FacetCommon, traits_internal::world_context_common::ContextCommon};

use crate::{Collider, ColliderSnapshot};

/// Every enabled collider in `context`, posed by [`live_world_matrix`] (this tick's
/// transforms, not the `ws_matrix` cached by the last transform walk).
pub fn collect_live_colliders(context: &Context3D) -> Vec<ColliderSnapshot> {
    let mut snapshots: Vec<ColliderSnapshot> = Vec::new();
    for collider in context.get::<Collider>() {
        let form = collider.form();
        if !form.enabled_in_hierachy() {
            continue;
        }
        let Some(matrix) = live_world_matrix(&form) else {
            continue;
        };
        snapshots.push(ColliderSnapshot {
            guid: form.instance_id(),
            matrix,
            shape: collider.shape.clone(),
            sensor: collider.sensor,
            filter_group: collider.filter_group,
            filter_mask: collider.filter_mask,
        });
    }
    snapshots
}

/// Composes the world matrix from the current local transforms along the parent chain,
/// as `update_transform3d` does. None if any ancestor lacks a `Transform3D`.
pub fn live_world_matrix(form: &Form) -> Option<Matrix4x4> {
    let mut chain: Vec<Matrix4x4> = Vec::new();
    let mut current = form.clone();
    loop {
        chain.push(current.get_facet::<Transform3D>()?.get_matrix());
        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }
    let mut world_matrix = *chain.last()?;
    for local in chain.iter().rev().skip(1) {
        world_matrix = Matrix4x4::multiply(&world_matrix, local);
    }
    Some(world_matrix)
}
