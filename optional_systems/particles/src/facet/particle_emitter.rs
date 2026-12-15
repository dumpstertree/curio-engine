use crate::{Effect, EffectPosition, ParticleEmitterBuilder, ParticleEmitterRequest, ParticleHandle};
use curio_core::{FieldState, Quaternion, Vector3};
use facet::facet;
use gameplay::{form_guid::FormGuid, traits::field_override::FieldOverride};

/// Plays a `.particles` effect from its Form, following it unless `follow` is false (then it stays where the Form was when it started).
/// Disabling the Form clears the effect, and enabling it again restarts it. Optional fields fall back to: follow true, looping from the asset, scale 1.
#[facet]
pub struct ParticleEmitter {
    pub effect: Option<i16>,
    pub play_on_spawn: bool,
    pub looping: Option<bool>,
    pub follow: Option<bool>,
    pub scale: Option<f32>,
    pub handle: Option<ParticleHandle>,
    pub started: bool,
    pub request: Option<ParticleEmitterRequest>,
    pub cleared_by_disable: bool,
}
impl ParticleEmitter {
    pub fn builder() -> ParticleEmitterBuilder {
        ParticleEmitterBuilder::new()
    }
    pub fn play(&mut self) {
        self.request = Some(ParticleEmitterRequest::Play);
    }
    pub fn pause(&mut self) {
        self.request = Some(ParticleEmitterRequest::Pause);
    }
    pub fn resume(&mut self) {
        self.request = Some(ParticleEmitterRequest::Resume);
    }
    pub fn stop(&mut self) {
        self.request = Some(ParticleEmitterRequest::Stop);
    }
    pub fn clear(&mut self) {
        self.request = Some(ParticleEmitterRequest::Clear);
    }
    pub fn is_following(&self) -> bool {
        self.follow.unwrap_or(true)
    }
    /// The `Effect` this facet plays from a Form at `position` and `rotation`, or `None` with no effect set.
    pub fn to_effect(&self, form_id: FormGuid, position: Vector3, rotation: Quaternion) -> Option<Effect> {
        let mut effect = Effect::asset(self.effect?);
        effect.looping = self.looping;
        effect.scale = self.scale.unwrap_or(1.0);
        if self.is_following() {
            effect.position = EffectPosition::Follow(form_id);
        } else {
            effect.position = EffectPosition::At(position);
            effect.rotation = rotation;
        }
        Some(effect)
    }
}
impl FieldOverride for ParticleEmitter {
    fn apply(&mut self, field: &str, value: &str) {
        let value = value.trim();
        match field {
            "effect" => self.effect = value.parse().ok().or(self.effect),
            "play_on_spawn" => self.play_on_spawn = value.parse().unwrap_or(self.play_on_spawn),
            "looping" => self.looping = value.parse().ok().or(self.looping),
            "follow" => self.follow = value.parse().ok().or(self.follow),
            "scale" => self.scale = value.parse().ok().or(self.scale),
            _ => {}
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("effect", self.effect),
            FieldState::new("play_on_spawn", self.play_on_spawn),
            FieldState::new("looping", self.looping),
            FieldState::new("follow", self.is_following()),
            FieldState::new("scale", self.scale.unwrap_or(1.0)),
        ]
    }
}
