use curio_core::Vector3;
use gameplay::form_guid::FormGuid;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SoundPosition {
    /// 2D: no position and no distance falloff.
    #[default]
    Flat,
    /// 3D at a fixed world position.
    At(Vector3),
    /// 3D at the world position of the Form with this instance id, updated every tick. Stops when the Form is destroyed.
    Follow(FormGuid),
}
