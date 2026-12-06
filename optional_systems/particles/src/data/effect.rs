use crate::EffectPosition;
use curio_core::{Color, Quaternion, Vector3};
use gameplay::form::Form;
use serde::{Deserialize, Serialize};

/// Describes an effect to play. Build one with `Effect::asset`, then pass it to `ledger.particles().play`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    /// Uid of a `ParticleEffectAsset`.
    pub asset: i16,
    pub position: EffectPosition,
    /// Turns the emitter shape; ignored while following a Form, which uses the Form's rotation.
    pub rotation: Quaternion,
    /// Overrides the asset's `looping`.
    pub looping: Option<bool>,
    /// Multiplies the colour of every particle.
    pub tint: Color,
    /// Multiplies the asset's `rate` (not bursts).
    pub rate_scale: f32,
    /// Multiplies particle size, speed and the emitter shape.
    pub scale: f32,
    /// Fixes the random sequence; without one it comes from the handle, so a run plays out the same every time.
    pub seed: Option<u64>,
}
impl Effect {
    pub fn asset(uid: i16) -> Effect {
        Effect {
            asset: uid,
            position: EffectPosition::default(),
            rotation: Quaternion::identity(),
            looping: None,
            tint: Color::white(),
            rate_scale: 1.0,
            scale: 1.0,
            seed: None,
        }
    }
}
// builder
impl Effect {
    pub fn at(mut self, position: Vector3) -> Effect {
        self.position = EffectPosition::At(position);
        self
    }
    /// Plays at the Form's world position and rotation, moving with it. Stops emitting when the Form is destroyed.
    pub fn follow(mut self, form: &Form) -> Effect {
        self.position = EffectPosition::Follow(form.instance_id());
        self
    }
    pub fn rotation(mut self, rotation: Quaternion) -> Effect {
        self.rotation = rotation;
        self
    }
    pub fn looping(mut self, looping: bool) -> Effect {
        self.looping = Some(looping);
        self
    }
    pub fn tint(mut self, tint: Color) -> Effect {
        self.tint = tint;
        self
    }
    pub fn rate_scale(mut self, rate_scale: f32) -> Effect {
        self.rate_scale = rate_scale;
        self
    }
    pub fn scale(mut self, scale: f32) -> Effect {
        self.scale = scale;
        self
    }
    pub fn seed(mut self, seed: u64) -> Effect {
        self.seed = Some(seed);
        self
    }
}
