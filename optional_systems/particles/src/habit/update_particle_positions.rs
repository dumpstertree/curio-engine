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
use std::collections::HashMap;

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
        let follows_any = ledger
            .read::<SysRecordParticles>()
            .playbacks
            .iter()
            .any(|p| matches!(p.effect.position, EffectPosition::Follow(_)));
        if !follows_any {
            return;
        }
        let mut forms: HashMap<FormGuid, (Vector3, Quaternion)> = HashMap::new();
        world.edit::<&Transform3D>(|q| {
            for (_entity, transform) in q {
                forms.insert(transform.form().instance_id(), (transform.ws_matrix.extract_position(), transform.ws_matrix.extract_rotation()));
            }
        });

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
