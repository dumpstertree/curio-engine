use crate::DEFAULT_MAX_PARTICLES;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// Instance-wide particle limits. Effects stop emitting while the instance is at its cap.
#[record(name = "ParticleSettings", ownership = RecordScope::Instance)]
pub struct SysRecordParticleSettings {
    /// Live particles across every effect; 0 means `DEFAULT_MAX_PARTICLES`.
    pub max_particles: u32,
}
impl SysRecordParticleSettings {
    pub fn cap(&self) -> u32 {
        if self.max_particles == 0 { DEFAULT_MAX_PARTICLES } else { self.max_particles }
    }
}
impl RecordOverride for SysRecordParticleSettings {
    fn set_state(&mut self, field: &str, value: &str) {
        if field == "max_particles" {
            self.max_particles = value.trim().parse().unwrap_or(self.max_particles);
        }
    }
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("max_particles", self.cap())]
    }
}
