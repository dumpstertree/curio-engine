use crate::{AudioListener, AudioState, SoundPosition, SysRecordAudio};
use camera::SysRecordCamera;
use curio_core::{Ledger, Nerve, NetworkModes, Vector3};
use gameplay::{
    built_in::facet::transform::transform3d::Transform3D,
    context_3d::Context3D,
    form_guid::FormGuid,
    traits::{facet_common::FacetCommon, habit::Habit, scope::Scope},
    traits_internal::world_context_common::ContextCommon,
};
use habit::habit;
use std::collections::HashMap;

/// Moves the listener to the `AudioListener` (or the camera), moves sounds that follow a Form, and stops them when it is gone.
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
        let mut listener = None;
        world.edit::<(&Transform3D, &AudioListener)>(|q| {
            for (_entity, (transform, l)) in q {
                if listener.is_none() && l.form().enabled_in_hierachy() {
                    listener = Some((transform.ws_matrix.extract_position(), transform.ws_matrix.extract_rotation()));
                }
            }
        });
        let (position, rotation) = listener.unwrap_or_else(|| {
            let camera = ledger.read::<SysRecordCamera>();
            (camera.cameras.position, camera.cameras.rotation)
        });

        let audio = ledger.read::<SysRecordAudio>();
        let follows_any = audio
            .voices
            .iter()
            .any(|v| matches!(v.sound.position, SoundPosition::Follow(_)) && v.state != AudioState::Stopped);
        let mut forms: HashMap<FormGuid, Vector3> = HashMap::new();
        if follows_any {
            world.edit::<&Transform3D>(|q| {
                for (_entity, transform) in q {
                    forms.insert(transform.form().instance_id(), transform.ws_matrix.extract_position());
                }
            });
        }

        ledger.write::<SysRecordAudio>(|audio| {
            audio.set_listener(position, rotation);
            let mut gone = Vec::new();
            for voice in audio.voices.iter_mut() {
                let SoundPosition::Follow(form_id) = voice.sound.position else { continue };
                match forms.get(&form_id) {
                    Some(p) => voice.position = Some(*p),
                    None if voice.state != AudioState::Stopped => gone.push(voice.handle),
                    None => {}
                }
            }
            for handle in gone {
                audio.stop(handle, 0.0);
            }
        });
    }
}
