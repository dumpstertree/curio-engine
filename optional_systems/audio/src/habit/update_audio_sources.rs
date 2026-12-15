use crate::{AudioSource, AudioSourceRequest, AudioState, SysRecordAudio};
use curio_core::{Ledger, Nerve, NetworkModes};
use gameplay::{
    context_3d::Context3D,
    form_guid::FormGuid,
    traits::{facet_common::FacetCommon, habit::Habit, scope::Scope},
    traits_internal::world_context_common::ContextCommon,
};
use habit::habit;

/// Turns `AudioSource` facets into sounds: play on spawn, their play/pause/resume/stop calls, and pausing while disabled.
#[habit]
pub struct Instance {}
impl Scope for Instance {
    fn is_enabled(&mut self, _ledger: &mut Ledger) -> bool {
        true
    }
    fn run_on_instance(&mut self, _ledger: &mut Ledger) -> Vec<NetworkModes> {
        // hosts never make sound, so their sources stay idle
        NetworkModes::all_peer()
    }
}
impl Habit for Instance {
    fn tick(&mut self, ledger: &mut Ledger, world: &mut Context3D, _: &mut Nerve) {
        world.edit::<&mut AudioSource>(|q| {
            for (_entity, source) in q {
                let form = source.form();
                let enabled = form.enabled_in_hierachy();
                ledger.write::<SysRecordAudio>(|audio| update_source(audio, source, form.instance_id(), enabled));
            }
        });
    }
}
fn update_source(audio: &mut SysRecordAudio, source: &mut AudioSource, form_id: FormGuid, enabled: bool) {
    let state = source
        .handle
        .map(|h| audio.state(h))
        .unwrap_or(AudioState::Stopped);
    if state == AudioState::Stopped {
        source.handle = None;
        source.paused_by_disable = false;
    }

    let mut request = source.request.take();
    if !source.started && enabled {
        source.started = true;
        if source.play_on_spawn && request.is_none() {
            request = Some(AudioSourceRequest::Play);
        }
    }
    match request {
        Some(AudioSourceRequest::Play) => {
            if let Some(handle) = source.handle.take() {
                audio.stop(handle, 0.0);
            }
            source.handle = source.to_sound(form_id).map(|sound| audio.play(sound));
            source.paused_by_disable = false;
        }
        Some(AudioSourceRequest::Pause) => source.handle.iter().for_each(|&h| audio.pause(h, 0.0)),
        Some(AudioSourceRequest::Resume) => source.handle.iter().for_each(|&h| audio.resume(h, 0.0)),
        Some(AudioSourceRequest::Stop) => {
            if let Some(handle) = source.handle.take() {
                audio.stop(handle, 0.0);
            }
        }
        None => {}
    }

    // a disabled Form goes quiet and picks up where it left off when enabled again
    let Some(handle) = source.handle else { return };
    match (enabled, audio.state(handle)) {
        (false, AudioState::Playing) => {
            audio.pause(handle, 0.0);
            source.paused_by_disable = true;
        }
        (true, AudioState::Paused) if source.paused_by_disable => {
            audio.resume(handle, 0.0);
            source.paused_by_disable = false;
        }
        _ => {}
    }
}
