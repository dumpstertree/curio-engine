use curio_core::Vector3;
use gameplay::form_guid::FormGuid;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum EffectPosition {
    /// A fixed world position.
    At(Vector3),
    /// The world position and rotation of the Form with this instance id, updated every tick. Stops when the Form is destroyed.
    Follow(FormGuid),
}
impl Default for EffectPosition {
    fn default() -> Self {
        EffectPosition::At(Vector3::zero())
    }
}
