use crate::{Effect, EffectPosition, ParticleCommand, ParticleHandle, ParticlePlayback, ParticleState};
use curio_core::{Color, FieldState, Quaternion, RecordOverride, RecordScope, Vector3};
use record::record;

/// Every effect this instance has asked for, and one-off commands for the particle system component.
/// Use `ledger.particles()` (from `ExtensionsLedger`) rather than editing it by hand.
#[record(name = "Particles", ownership = RecordScope::Instance)]
pub struct SysRecordParticles {
    pub next_handle: u64,
    pub commands: Vec<ParticleCommand>,
    pub playbacks: Vec<ParticlePlayback>,
}
impl SysRecordParticles {
    pub fn play(&mut self, effect: Effect) -> ParticleHandle {
        self.next_handle += 1;
        let handle = ParticleHandle(self.next_handle);
        let (position, rotation) = match effect.position {
            EffectPosition::At(position) => (Some(position), effect.rotation),
            // filled in by the follow habit; the effect waits until then
            EffectPosition::Follow(_) => (None, Quaternion::identity()),
        };
        self.playbacks.push(ParticlePlayback {
            handle,
            effect,
            state: ParticleState::Playing,
            position,
            rotation,
            live_particles: 0,
        });
        handle
    }
    pub fn pause(&mut self, handle: ParticleHandle) {
        self.set_state_if(handle, ParticleState::Playing, ParticleState::Paused);
    }
    pub fn resume(&mut self, handle: ParticleHandle) {
        self.set_state_if(handle, ParticleState::Paused, ParticleState::Playing);
    }
    /// Stops emitting; live particles play out and the effect finishes when the last one dies.
    pub fn stop(&mut self, handle: ParticleHandle) {
        if let Some(p) = self
            .playback_mut(handle)
            .filter(|p| matches!(p.state, ParticleState::Playing | ParticleState::Paused))
        {
            p.state = ParticleState::Stopping;
        }
    }
    /// Removes the effect and its particles at once; it reads as `Finished` straight away.
    pub fn clear(&mut self, handle: ParticleHandle) {
        self.playbacks.retain(|p| p.handle != handle);
        self.commands.retain(|c| match c {
            ParticleCommand::Burst { handle: h, .. } => *h != handle,
        });
    }
    /// Emits `count` extra particles on the next tick, even while stopping.
    pub fn burst(&mut self, handle: ParticleHandle, count: u32) {
        if self.playback(handle).is_some() && count > 0 {
            self.commands.push(ParticleCommand::Burst { handle, count });
        }
    }
    pub fn set_rate_scale(&mut self, handle: ParticleHandle, rate_scale: f32) {
        if let Some(p) = self.playback_mut(handle) {
            p.effect.rate_scale = rate_scale;
        }
    }
    pub fn set_tint(&mut self, handle: ParticleHandle, tint: Color) {
        if let Some(p) = self.playback_mut(handle) {
            p.effect.tint = tint;
        }
    }
    /// Moves an effect played `at` a point (not one following a Form).
    pub fn set_transform(&mut self, handle: ParticleHandle, position: Vector3, rotation: Quaternion) {
        if let Some(p) = self
            .playback_mut(handle)
            .filter(|p| matches!(p.effect.position, EffectPosition::At(_)))
        {
            p.effect.position = EffectPosition::At(position);
            p.effect.rotation = rotation;
            p.position = Some(position);
            p.rotation = rotation;
        }
    }
    /// `Finished` for effects that are done, were cleared, or were never played.
    pub fn state(&self, handle: ParticleHandle) -> ParticleState {
        self.playback(handle)
            .map(|p| p.state)
            .unwrap_or(ParticleState::Finished)
    }
    pub fn playback(&self, handle: ParticleHandle) -> Option<&ParticlePlayback> {
        self.playbacks.iter().find(|p| p.handle == handle)
    }
    pub fn playback_mut(&mut self, handle: ParticleHandle) -> Option<&mut ParticlePlayback> {
        self.playbacks.iter_mut().find(|p| p.handle == handle)
    }
    pub fn live_particles(&self) -> u32 {
        self.playbacks.iter().map(|p| p.live_particles).sum()
    }
    fn set_state_if(&mut self, handle: ParticleHandle, from: ParticleState, to: ParticleState) {
        if let Some(p) = self.playback_mut(handle).filter(|p| p.state == from) {
            p.state = to;
        }
    }
}
impl RecordOverride for SysRecordParticles {
    fn set_state(&mut self, _: &str, _: &str) {}
    fn get_state(&self) -> Vec<FieldState> {
        vec![
            FieldState::new("playbacks", &self.playbacks), //
            FieldState::new("pending_commands", &self.commands),
            FieldState::new("live_particles", self.live_particles()),
        ]
    }
}
