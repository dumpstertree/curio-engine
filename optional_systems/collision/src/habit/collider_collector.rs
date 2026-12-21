use curio_core::{Ledger, Nerve, NetworkModes};
use gameplay::{
    context_3d::Context3D,
    traits::{habit::Habit, scope::Scope},
};
use habit::habit;

use crate::{SysRecordCollider, collect_live_colliders};

/// Copies every enabled collider in the world, with this tick's world matrix, into
/// `SysRecordCollider` once per frame. It builds the matrix from live local transforms
/// because the built-in transform walk runs after this habit.
#[habit]
pub struct ColliderCollector {}
impl Scope for ColliderCollector {
    fn is_enabled(&mut self, _ledger: &mut Ledger) -> bool {
        true
    }
    fn run_on_instance(&mut self, _ledger: &mut Ledger) -> Vec<NetworkModes> {
        NetworkModes::all()
    }
}
impl Habit for ColliderCollector {
    fn did_tick(&mut self, state: &mut Ledger, world: &mut Context3D, _: &mut Nerve) {
        let colliders = collect_live_colliders(world);
        state.write::<SysRecordCollider>(|x| {
            x.colliders = colliders;
        });
    }
}
