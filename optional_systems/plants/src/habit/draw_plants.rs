use crate::Plant;
use camera::SysRecordCamera;
use curio_core::{Ledger, Nerve, NetworkModes};
use ext_rendering::SysRecordRendering;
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
    fn did_tick(&mut self, state: &mut Ledger, world: &mut Context3D, _: &mut Nerve) {
        let eye = state.read::<SysRecordCamera>().cameras.position;
        let mut calls = vec![];
        world.edit::<(&mut Plant, &Transform3D)>(|query| {
            for (_, (plant, transform)) in query {
                if !plant.form().enabled_in_hierachy() {
                    continue;
                }
                let m = transform.ws_matrix;
                // not placed yet: growing it here would be for nothing
                let p = transform.position;
                if m.model[3][..3] == [0.0; 3] && (p.x, p.y, p.z) != (0.0, 0.0, 0.0) {
                    continue;
                }
                let distance = ((m.model[3][0] - eye.x).powi(2) + (m.model[3][1] - eye.y).powi(2) + (m.model[3][2] - eye.z).powi(2)).sqrt();
                calls.extend(plant.draw_calls(&m, distance));
            }
        });
        state.write::<SysRecordRendering>(|x| x.draw_calls.extend(calls));
    }
}
