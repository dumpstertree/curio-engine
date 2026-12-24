use curio_core::{Ledger, Nerve, NetworkModes};
use ext_rendering::SysRecordRendering;
use gameplay::{
    built_in::facet::transform::transform3d::Transform3D,
    context_3d::Context3D,
    traits::{facet_common::FacetCommon, habit::Habit, scope::Scope},
    traits_internal::world_context_common::ContextCommon,
};
use habit::habit;

use crate::RendererStatic;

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
    fn did_tick(&mut self, state: &mut Ledger, world: &mut Context3D, _: &mut Nerve) {
        // edit the state
        state.write::<SysRecordRendering>(|x| {
            // iterate over each transform3d + renderer
            world.edit::<(&RendererStatic, &Transform3D)>(|query| {
                for (_, (renderer, transform)) in query {
                    // guard - not enabled
                    if !renderer.form().enabled_in_hierachy() {
                        continue;
                    }

                    x.draw_calls
                        .extend(renderer.draw_calls(transform.get_world_matrix(world)));
                }
            });
        });
    }
}
