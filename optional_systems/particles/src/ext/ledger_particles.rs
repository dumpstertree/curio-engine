use crate::{Effect, ParticleHandle, ParticleState, SysRecordParticleSettings, SysRecordParticles};
use curio_core::{Color, Ledger, Quaternion, Vector3};

/// Plays and controls particle effects through this instance's `SysRecordParticles`. Get one with `ledger.particles()`.
pub struct LedgerParticles<'a> {
    ledger: &'a mut Ledger,
}
impl<'a> LedgerParticles<'a> {
    pub fn new(ledger: &'a mut Ledger) -> LedgerParticles<'a> {
        LedgerParticles { ledger }
    }
    pub fn play(&mut self, effect: Effect) -> ParticleHandle {
        let mut handle = ParticleHandle::default();
        self.ledger
            .write::<SysRecordParticles>(|p| handle = p.play(effect));
        handle
    }
    pub fn pause(&mut self, handle: ParticleHandle) {
        self.ledger.write::<SysRecordParticles>(|p| p.pause(handle));
    }
    pub fn resume(&mut self, handle: ParticleHandle) {
        self.ledger
            .write::<SysRecordParticles>(|p| p.resume(handle));
    }
    pub fn stop(&mut self, handle: ParticleHandle) {
        self.ledger.write::<SysRecordParticles>(|p| p.stop(handle));
    }
    pub fn clear(&mut self, handle: ParticleHandle) {
        self.ledger.write::<SysRecordParticles>(|p| p.clear(handle));
    }
    pub fn burst(&mut self, handle: ParticleHandle, count: u32) {
        self.ledger
            .write::<SysRecordParticles>(|p| p.burst(handle, count));
    }
    pub fn set_rate_scale(&mut self, handle: ParticleHandle, rate_scale: f32) {
        self.ledger
            .write::<SysRecordParticles>(|p| p.set_rate_scale(handle, rate_scale));
    }
    pub fn set_tint(&mut self, handle: ParticleHandle, tint: Color) {
        self.ledger
            .write::<SysRecordParticles>(|p| p.set_tint(handle, tint));
    }
    pub fn set_transform(&mut self, handle: ParticleHandle, position: Vector3, rotation: Quaternion) {
        self.ledger
            .write::<SysRecordParticles>(|p| p.set_transform(handle, position, rotation));
    }
    pub fn state(&self, handle: ParticleHandle) -> ParticleState {
        self.ledger.read::<SysRecordParticles>().state(handle)
    }
    pub fn is_playing(&self, handle: ParticleHandle) -> bool {
        self.state(handle) == ParticleState::Playing
    }
    /// Live particles of one effect, as of the last particle tick.
    pub fn live_particles(&self, handle: ParticleHandle) -> u32 {
        self.ledger
            .read::<SysRecordParticles>()
            .playback(handle)
            .map(|p| p.live_particles)
            .unwrap_or(0)
    }
    pub fn set_max_particles(&mut self, max_particles: u32) {
        self.ledger
            .write::<SysRecordParticleSettings>(|s| s.max_particles = max_particles);
    }
}
