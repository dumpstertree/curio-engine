use curio_core::FieldState;
use facet::facet;
use gameplay::traits::field_override::FieldOverride;

/// Hears 3D sounds from its Form's position and facing. Without one, the instance's camera is the listener.
#[facet]
pub struct AudioListener {}
impl AudioListener {
    pub fn new() -> AudioListener {
        AudioListener::default()
    }
}
impl FieldOverride for AudioListener {
    fn apply(&mut self, _: &str, _: &str) {}
    fn get_state(&self) -> Vec<FieldState> {
        vec![]
    }
}
