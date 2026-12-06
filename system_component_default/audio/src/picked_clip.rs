use kira::sound::static_sound::StaticSoundData;

/// A decoded clip chosen for a sound, with the volume and pitch multipliers its group rolled.
pub struct PickedClip {
    pub data: StaticSoundData,
    pub volume_roll: f32,
    pub pitch_roll: f32,
}
