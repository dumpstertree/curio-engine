use curio_core::Matrix4x4;
use gameplay::{built_in::facet::transform::transform3d::Transform3D, context_3d::Context3D, form::Form, traits::facet_common::FacetCommon, traits_internal::world_context_common::ContextCommon};
use std::collections::HashMap;

/// This tick's local matrix of every Form with a `Transform3D`. Particle habits run before the transform walk, so `ws_matrix` may still be last tick's (or identity on a new Form).
pub(crate) fn local_matrices(world: &mut Context3D) -> HashMap<Form, Matrix4x4> {
    let mut locals = HashMap::new();
    world.edit::<&Transform3D>(|q| {
        for (_entity, transform) in q {
            locals.insert(transform.form(), transform.get_matrix());
        }
    });
    locals
}

/// Composes `local` (the Form's own matrix) with its ancestors' the way `update_transform3d` does: ancestors without a `Transform3D` count as identity.
pub(crate) fn live_world_matrix(form: &Form, local: Matrix4x4, locals: &HashMap<Form, Matrix4x4>) -> Matrix4x4 {
    let mut matrix = local;
    let mut ancestor = form.parent();
    while let Some(cur) = ancestor {
        if let Some(local) = locals.get(&cur) {
            matrix = Matrix4x4::multiply(local, &matrix);
        }
        ancestor = cur.parent();
    }
    matrix
}
