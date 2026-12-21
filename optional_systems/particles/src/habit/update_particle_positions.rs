use crate::live::live_world_matrix::{live_world_matrix, local_matrices};
use crate::{EffectPosition, ParticleState, SysRecordParticles};
use curio_core::{Ledger, Nerve, NetworkModes, Quaternion, Vector3};
use gameplay::{
    built_in::facet::transform::transform3d::Transform3D,
    context_3d::Context3D,
    form_guid::FormGuid,
    traits::{facet_common::FacetCommon, habit::Habit, scope::Scope},
    traits_internal::world_context_common::ContextCommon,
};
use habit::habit;
use std::collections::{HashMap, HashSet};

/// Moves effects that follow a Form to its world position and rotation, and stops them when it is gone.
#[habit]
pub struct Instance {}
impl Scope for Instance {
    fn is_enabled(&mut self, _ledger: &mut Ledger) -> bool {
        true
    }
    fn run_on_instance(&mut self, _ledger: &mut Ledger) -> Vec<NetworkModes> {
        NetworkModes::all_peer()
    }
}
impl Habit for Instance {
    fn tick(&mut self, ledger: &mut Ledger, world: &mut Context3D, _: &mut Nerve) {
        let followed: HashSet<FormGuid> = ledger
            .read::<SysRecordParticles>()
            .playbacks
            .iter()
            .filter_map(|p| match p.effect.position {
                EffectPosition::Follow(form_id) => Some(form_id),
                _ => None,
            })
            .collect();
        if followed.is_empty() {
            return;
        }
        // this runs before the transform walk, so world matrices come from this tick's local transforms
        let locals = local_matrices(world);
        let forms: HashMap<FormGuid, (Vector3, Quaternion)> = locals
            .iter()
            .filter(|(form, _)| followed.contains(&form.instance_id()))
            .map(|(form, local)| {
                let matrix = live_world_matrix(form, *local, &locals);
                (form.instance_id(), (matrix.extract_position(), matrix.extract_rotation()))
            })
            .collect();

        ledger.write::<SysRecordParticles>(|particles| {
            let mut gone = Vec::new();
            for playback in particles.playbacks.iter_mut() {
                let EffectPosition::Follow(form_id) = playback.effect.position else { continue };
                match forms.get(&form_id) {
                    Some((position, rotation)) => {
                        playback.position = Some(*position);
                        playback.rotation = *rotation;
                    }
                    None if playback.state != ParticleState::Stopping => gone.push(playback.handle),
                    None => {}
                }
            }
            for handle in gone {
                particles.stop(handle);
            }
        });
    }
}
