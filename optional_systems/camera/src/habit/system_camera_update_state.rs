use crate::{Camera, SysRecordCamera};
use curio_core::{Ledger, Nerve, NetworkModes};
use gameplay::{
    built_in::facet::transform::transform3d::Transform3D,
    context_3d::Context3D,
    traits::{facet_common::FacetCommon, habit::Habit, scope::Scope},
    traits_internal::world_context_common::ContextCommon,
};
use habit::habit;

#[habit]
pub struct Instance {}
impl Scope for Instance {
    fn is_enabled(&mut self, _ledger: &mut Ledger) -> bool {
        true
    }
    fn run_on_instance(&mut self, _ledger: &mut Ledger) -> Vec<NetworkModes> {
        NetworkModes::all()
    }
}
impl Habit for Instance {
    fn tick(&mut self, state: &mut Ledger, world: &mut Context3D, _: &mut Nerve) {
        // the first enabled camera drives the view, as the first enabled listener does for audio
        let mut view = None;
        world.edit::<(&Transform3D, &Camera)>(|q| {
            for (_entity, (transform, camera)) in q {
                if view.is_none() && camera.form().enabled_in_hierachy() {
                    let matrix = transform.get_world_matrix(world);
                    view = Some((matrix.extract_position(), matrix.extract_rotation(), camera.fov));
                }
            }
        });
        if let Some((position, rotation, fov)) = view {
            state.write::<SysRecordCamera>(|x| {
                x.cameras.position = position;
                x.cameras.rotation = rotation;
                x.cameras.fovy = fov;
            });
        }
    }
}
