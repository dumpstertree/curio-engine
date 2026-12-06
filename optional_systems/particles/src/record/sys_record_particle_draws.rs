use crate::ParticleDrawCall;
use curio_core::{FieldState, RecordOverride, RecordScope};
use record::record;

/// This frame's particles for the renderer: filled by the particle system component, drawn and cleared by the graphics one.
#[record(name = "ParticleDraws", ownership = RecordScope::Instance)]
pub struct SysRecordParticleDraws {
    pub draw_calls: Vec<ParticleDrawCall>,
}
impl RecordOverride for SysRecordParticleDraws {
    fn set_state(&mut self, _: &str, _: &str) {}
    fn get_state(&self) -> Vec<FieldState> {
        vec![FieldState::new("num_calls", self.draw_calls.len())]
    }
}
