use crate::{AudioListener, AudioState, SoundPosition, SysRecordAudio};
use camera::SysRecordCamera;
use curio_core::{Ledger, Matrix4x4, Nerve, NetworkModes, Vector3};
use gameplay::{
    built_in::facet::transform::transform3d::Transform3D,
    context_3d::Context3D,
    form::Form,
    form_guid::FormGuid,
    traits::{facet_common::FacetCommon, habit::Habit, scope::Scope},
    traits_internal::world_context_common::ContextCommon,
};
use habit::habit;
use std::collections::{HashMap, HashSet};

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
        // this runs before the transform walk, so world matrices come from this tick's local transforms
        let mut locals: HashMap<Form, Matrix4x4> = HashMap::new();
        world.edit::<&Transform3D>(|q| {
            for (_entity, transform) in q {
                locals.insert(transform.form(), transform.get_matrix());
            }
        });

        let mut listener = None;
        world.edit::<(&Transform3D, &AudioListener)>(|q| {
            for (_entity, (transform, l)) in q {
                if listener.is_none() && l.form().enabled_in_hierachy() {
                    let matrix = live_world_matrix(&transform.form(), &locals);
                    listener = Some((matrix.extract_position(), matrix.extract_rotation()));
                }
            }
        });
        let (position, rotation) = listener.unwrap_or_else(|| {
            let camera = ledger.read::<SysRecordCamera>();
            (camera.cameras.position, camera.cameras.rotation)
        });

        let audio = ledger.read::<SysRecordAudio>();
        let followed: HashSet<FormGuid> = audio
            .voices
            .iter()
            .filter(|v| v.state != AudioState::Stopped)
            .filter_map(|v| match v.sound.position {
                SoundPosition::Follow(form_id) => Some(form_id),
                _ => None,
            })
            .collect();
        let forms: HashMap<FormGuid, Vector3> = locals
            .keys()
            .filter(|form| followed.contains(&form.instance_id()))
            .map(|form| (form.instance_id(), live_world_matrix(form, &locals).extract_position()))
            .collect();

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

/// Composes the local matrices up the parent chain the way `update_transform3d` does: ancestors without a `Transform3D` count as identity.
fn live_world_matrix(form: &Form, locals: &HashMap<Form, Matrix4x4>) -> Matrix4x4 {
    let mut matrix = locals[form];
    let mut ancestor = form.parent();
    while let Some(cur) = ancestor {
        if let Some(local) = locals.get(&cur) {
            matrix = Matrix4x4::multiply(local, &matrix);
        }
        ancestor = cur.parent();
    }
    matrix
}
