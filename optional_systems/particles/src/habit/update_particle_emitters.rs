use crate::live::live_world_matrix::{live_world_matrix, local_matrices};
use crate::{ParticleEmitter, ParticleEmitterRequest, ParticleState, SysRecordParticles};
use curio_core::{Ledger, Nerve, NetworkModes, Quaternion, Vector3};
use gameplay::{
    built_in::facet::transform::transform3d::Transform3D,
    context_3d::Context3D,
    form_guid::FormGuid,
    traits::{facet_common::FacetCommon, habit::Habit, scope::Scope},
    traits_internal::world_context_common::ContextCommon,
};
use habit::habit;

/// Turns `ParticleEmitter` facets into effects: play on spawn, their control calls, and clearing while disabled.
#[habit]
pub struct Instance {}
impl Scope for Instance {
    fn is_enabled(&mut self, _ledger: &mut Ledger) -> bool {
        true
    }
    fn run_on_instance(&mut self, _ledger: &mut Ledger) -> Vec<NetworkModes> {
        // hosts never draw, so their emitters stay idle
        NetworkModes::all_peer()
    }
}
impl Habit for Instance {
    fn tick(&mut self, ledger: &mut Ledger, world: &mut Context3D, _: &mut Nerve) {
        // only a fixed emitter that may start this tick bakes its place, so the parent chain is walked only then
        let mut places_needed = false;
        world.edit::<&ParticleEmitter>(|q| {
            places_needed = q
                .into_iter()
                .any(|(_entity, e)| !e.is_following() && (e.request.is_some() || !e.started || e.cleared_by_disable));
        });
        let locals = if places_needed { local_matrices(world) } else { Default::default() };
        world.edit::<(&Transform3D, &mut ParticleEmitter)>(|q| {
            for (_entity, (transform, emitter)) in q {
                let form = emitter.form();
                let enabled = form.enabled_in_hierachy();
                let place = || {
                    let matrix = live_world_matrix(&form, transform.get_matrix(), &locals);
                    (matrix.extract_position(), matrix.extract_rotation())
                };
                ledger.write::<SysRecordParticles>(|particles| update_emitter(particles, emitter, form.instance_id(), place, enabled));
            }
        });
    }
}
fn update_emitter(particles: &mut SysRecordParticles, emitter: &mut ParticleEmitter, form_id: FormGuid, place: impl FnOnce() -> (Vector3, Quaternion), enabled: bool) {
    if emitter
        .handle
        .is_some_and(|h| particles.state(h) == ParticleState::Finished)
    {
        emitter.handle = None;
    }

    let mut request = emitter.request.take();
    if !emitter.started && enabled {
        emitter.started = true;
        if emitter.play_on_spawn && request.is_none() {
            request = Some(ParticleEmitterRequest::Play);
        }
    }
    // coming back from a disable picks up a play that the disable cut off
    if enabled && emitter.cleared_by_disable {
        emitter.cleared_by_disable = false;
        if request.is_none() {
            request = Some(ParticleEmitterRequest::Play);
        }
    }
    match request {
        Some(ParticleEmitterRequest::Play) => {
            if let Some(handle) = emitter.handle.take() {
                particles.clear(handle);
            }
            // a following effect is placed by update_particle_positions, so only a fixed one needs its place here
            let (position, rotation) = if emitter.is_following() { (Vector3::zero(), Quaternion::identity()) } else { place() };
            emitter.handle = emitter
                .to_effect(form_id, position, rotation)
                .map(|effect| particles.play(effect));
        }
        Some(ParticleEmitterRequest::Pause) => emitter.handle.iter().for_each(|&h| particles.pause(h)),
        Some(ParticleEmitterRequest::Resume) => emitter.handle.iter().for_each(|&h| particles.resume(h)),
        Some(ParticleEmitterRequest::Stop) => emitter.handle.iter().for_each(|&h| particles.stop(h)),
        Some(ParticleEmitterRequest::Clear) => {
            if let Some(handle) = emitter.handle.take() {
                particles.clear(handle);
            }
        }
        None => {}
    }

    // a disabled Form shows nothing; only a still-emitting effect comes back when it is enabled
    if !enabled && let Some(handle) = emitter.handle {
        if matches!(particles.state(handle), ParticleState::Playing | ParticleState::Paused) {
            emitter.cleared_by_disable = true;
        }
        particles.clear(handle);
        emitter.handle = None;
    }
}
